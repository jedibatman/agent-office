// Renders an SVG to square PNGs with the Playwright Chromium the web tests use.
//
//   node web/scripts/render-icon.mjs [--mac-grid] <icon.svg> <size>:<out.png> [<size>:<out.png> ...]
//
// By default the SVG fills the whole canvas. With --mac-grid it follows the
// macOS app icon grid: the master's tile (its first <rect>, stroke included)
// is drawn 824/1024 of the canvas wide, centred, over a soft drop shadow.
// Anything left unpainted stays transparent.
import { readFileSync } from 'node:fs'
import { chromium } from '@playwright/test'

/** The share of the canvas a macOS app icon's tile takes (824 of 1024). */
const MAC_TILE = 824 / 1024

const args = process.argv.slice(2)
const macGrid = args[0] === '--mac-grid'
const [svgPath, ...jobs] = macGrid ? args.slice(1) : args
if (!svgPath || jobs.length === 0) {
  console.error('usage: render-icon.mjs [--mac-grid] <icon.svg> <size>:<out.png> [<size>:<out.png> ...]')
  process.exit(2)
}

const targets = jobs.map((job) => {
  const at = job.indexOf(':')
  const size = Number(job.slice(0, at))
  const out = job.slice(at + 1)
  if (at < 1 || !Number.isInteger(size) || size < 1 || !out) {
    console.error(`bad job "${job}": expected <size>:<out.png>`)
    process.exit(2)
  }
  return { size, out }
})

const svg = readFileSync(svgPath, 'utf8')

/** How much of the SVG's width its tile takes, for --mac-grid. */
function tileShare() {
  const viewBox = svg.match(/<svg\b[^>]*\bviewBox="[\d.\s-]+?\s([\d.]+)\s[\d.]+"/)
  const rect = svg.match(/<rect\b[^>]*>/)
  const width = rect?.[0].match(/\bwidth="([\d.]+)"/)
  if (!viewBox || !width) {
    console.error(`--mac-grid needs a viewBox and a tile <rect> with a width in ${svgPath}`)
    process.exit(2)
  }
  const stroke = Number(rect[0].match(/\bstroke-width="([\d.]+)"/)?.[1] ?? 0)
  return (Number(width[1]) + stroke) / Number(viewBox[1])
}

// The SVG's box, as a share of the canvas, so that its tile lands on the grid.
const box = macGrid ? MAC_TILE / tileShare() : 1

function html(size) {
  // A soft shadow below the tile, scaled from 1024 px: 10 px down, 10 px blur.
  const shadow = macGrid ? `filter: drop-shadow(0 ${size * 0.01}px ${size * 0.01}px rgb(0 0 0 / 0.3));` : ''
  return `<!doctype html><html><head><style>
html, body { margin: 0; width: 100%; height: 100%; background: transparent; }
body { display: flex; align-items: center; justify-content: center; }
svg { display: block; width: ${box * size}px; height: ${box * size}px; ${shadow} }
</style></head><body>${svg}</body></html>`
}

const browser = await chromium.launch()
try {
  for (const { size, out } of targets) {
    const page = await browser.newPage({ viewport: { width: size, height: size }, deviceScaleFactor: 1 })
    await page.setContent(html(size))
    await page.screenshot({ path: out, omitBackground: true })
    await page.close()
    console.log(`${out} (${size} px)`)
  }
} finally {
  await browser.close()
}
