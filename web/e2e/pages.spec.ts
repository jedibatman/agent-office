import { type Page, expect, test } from '@playwright/test'
import {
  SESSION,
  type Service,
  failOpening,
  fixture,
  hook,
  listen,
  opened,
  pair,
  patchState,
  publish,
  publishFixture,
  startService,
  stopService,
  watchForScript,
} from './harness'

let svc: Service

test.beforeEach(async () => {
  svc = await startService()
})

test.afterEach(async () => {
  await stopService(svc)
})

const main = (page: Page) => page.locator('main')

/** How many times `text` appears in the main area's text. */
async function occurrences(page: Page, text: string): Promise<number> {
  return ((await main(page).textContent()) ?? '').split(text).length - 1
}
const named = (page: Page, name: string) => page.getByRole('heading', { name, exact: true })
const heading = (page: Page, name: string) => main(page).getByRole('heading', { name, exact: true })

test('recommended_option_shows_its_why', async ({ page }) => {
  const options = [
    { id: 'a', name: 'Alpha', summary: 'What it is.', pros: ['A pro'], recommended: true, why: 'It is **quicker** here.' },
    { id: 'b', name: 'Beta', summary: 'The other one.', pros: ['Its pro'] },
  ]
  await publish(svc, 'opts', 'options', 'Pick', { questions: [{ id: 'q', title: 'Which?', options }] })
  await publish(svc, 'plan', 'plan', 'Pick', {
    sections: [{ heading: 'Step', body: 'Do it.', questions: ['q'] }],
    questions: [{ id: 'q', title: 'Which?', options }],
  })
  await publish(svc, 'blocks', 'blocks', 'Pick', {
    blocks: [
      { type: 'choice', id: 'one', label: 'One', options },
      { type: 'group', title: 'More', blocks: [{ type: 'multi', id: 'many', label: 'Many', options }] },
    ],
  })
  await pair(page, svc, '/pages/opts')
  for (const [path, cards] of [['opts', 1], ['plan', 1], ['blocks', 2]] as const) {
    await page.goto(`${svc.origin}/pages/${path}`)
    const picks = main(page).locator('.option').filter({ has: page.locator('.tag.recommended') })
    await expect(picks).toHaveCount(cards)
    for (const card of await picks.all()) {
      await expect(card.getByText('Why I Recommend This', { exact: true })).toBeVisible()
      await expect(card.locator('strong', { hasText: 'quicker' })).toBeVisible()
      const top = async (text: string) => (await card.getByText(text).boundingBox())!.y
      const order = [await top('What it is.'), await top('Why I Recommend This'), await top('here.'), await top('A pro')]
      expect(order, 'summary, label, reason, pros').toEqual([...order].sort((a, b) => a - b))
    }
    await expect(main(page).getByText('Why I Recommend This', { exact: true })).toHaveCount(cards)
  }
})

test('each_page_type_renders_from_fixture', async ({ page }) => {
  // The work fixture's rows are dated 11/29–12/2/2026; fix the clock so Stale and Done hold.
  await page.clock.setFixedTime(new Date('2026-12-03T12:00:00Z'))
  for (const name of ['options', 'decisions', 'plan', 'draft', 'checks', 'blocks']) {
    await publishFixture(svc, `fx-${name}`, fixture(name))
  }
  // The work fixture plus rows for the Done rule and an unreadable time.
  const work = fixture('work')
  const items = work.state?.items as Record<string, unknown>
  items['ab-1'] = { name: 'Old Spike', stage: 'Abandoned', updated: '2026-12-02T09:00:00Z' }
  items['mg-1'] = { name: 'Merged Branch', stage: 'Merged', updated: '2026-12-02T08:00:00Z' }
  items['bad-time'] = { name: 'Clockless Row', stage: 'Implementing', updated: 'whenever' }
  items['bad-done'] = { name: 'Clockless Closed', stage: 'Closed', updated: 'whenever' }
  await publishFixture(svc, 'fx-work', work)
  await publish(svc, 'fx-md-draft', 'draft', 'A Markdown Draft', {
    drafts: [{ id: 'm', target: 'Comment', name: 'Rendered First', text: 'Some **bold** words.', markdown: true }],
  })
  await publish(svc, 'fx-empty', 'decisions', 'Nothing Here', { asks: [] })
  await pair(page, svc, '/pages/fx-options')

  // Options: questions, option cards, Recommended, pros and cons, the Other
  // option and the note box (both defaults), Answer by, the item link.
  await expect(page.getByRole('heading', { level: 1, name: 'How Should Lab-03 Get Its Secrets?' })).toBeVisible()
  await expect(main(page).getByRole('link', { name: 'Lab-03 bring-up' })).toHaveAttribute('href', 'https://example.com/')
  await expect(main(page).locator('.item')).toHaveText('For Lab-03 bring-up')
  await expect(main(page).getByText('Answer by 12/9/2026')).toBeVisible()
  await expect(main(page).getByText('Two choices block the plan.')).toBeVisible()
  await expect(heading(page, 'Secret Source')).toBeVisible()
  await expect(heading(page, 'Rollout Order')).toBeVisible()
  await expect(main(page).locator('code', { hasText: 'hydrate.py' })).toBeVisible()
  for (const option of ['Secrets Library + Hydrate Job', 'Direct AWS Read', 'After Lab-02', 'Together']) {
    await expect(page.getByRole('radio', { name: option })).toBeEnabled()
  }
  await expect(page.getByRole('radio', { name: 'Other' })).toHaveCount(2)
  await expect(main(page).getByText('Recommended', { exact: true })).toHaveCount(2)
  await expect(main(page).getByText('No new IAM')).toBeVisible()
  await expect(main(page).getByText('Diverges from lab-01/lab-02')).toBeVisible()
  await expect(main(page).getByText('About 1 day')).toBeVisible()
  await expect(page.getByRole('textbox', { name: 'Note' })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Submit Decisions' })).toBeVisible()
  // Picking Other opens its text box.
  await page.getByRole('radio', { name: 'Other' }).first().check()
  await expect(page.getByRole('textbox', { name: 'Other answer for Secret Source' })).toHaveAttribute(
    'placeholder',
    'What should it be instead?',
  )

  // Decisions: each ask with its kind, change, reason and risk, and the default choices.
  await page.goto(`${svc.origin}/pages/fx-decisions`)
  await expect(page.getByRole('heading', { level: 1, name: 'Live Steps After Merge' })).toBeVisible()
  await expect(heading(page, 'Delete CloudConsole Volume on Lab-01')).toBeVisible()
  await expect(main(page).getByRole('link', { name: 'Post the Evidence Comment' })).toHaveAttribute('href', 'https://example.com/')
  await expect(heading(page, 'Split Metrics Clean-up Into Its Own Item')).toBeVisible()
  await expect(main(page).getByText('Live Write', { exact: true })).toBeVisible()
  await expect(main(page).getByText('Tracker Write', { exact: true })).toHaveCount(2)
  await expect(main(page).getByText('Saved connections are lost; none are in use.')).toBeVisible()
  for (const choice of ['Approve', 'Reject', 'Defer']) {
    await expect(page.getByRole('radio', { name: choice, exact: true })).toHaveCount(3)
  }
  await expect(page.getByRole('textbox', { name: 'Note on Delete CloudConsole Volume on Lab-01' })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Submit Decisions' })).toBeVisible()
  await page.goto(`${svc.origin}/pages/fx-empty`)
  await expect(main(page).getByText('Nothing to decide right now.')).toBeVisible()

  // Plan: sections with their questions inline, and the verdict.
  await page.goto(`${svc.origin}/pages/fx-plan`)
  await expect(page.getByRole('heading', { level: 1, name: 'Plan: Visitor Sign-In for Lab-01' })).toBeVisible()
  for (const h of ['1. Gate the Ingress', '2. Read Back', '3. Lab-02', 'Gate Placement', 'Soak Before Lab-02']) {
    await expect(heading(page, h)).toBeVisible()
  }
  await expect(main(page).locator('strong', { hasText: '302' })).toBeVisible()
  await expect(main(page).getByText('Staging stays on the private network')).toBeVisible()
  await expect(heading(page, 'Other Decisions')).toHaveCount(0)
  const gate = main(page).locator('section', { has: named(page, '1. Gate the Ingress') })
  await expect(gate.getByRole('radio', { name: 'Ingress Annotation' })).toBeVisible()
  await expect(page.getByRole('radio', { name: 'Approve Plan' })).toBeVisible()
  await expect(page.getByRole('radio', { name: 'Request Changes' })).toBeVisible()
  await expect(heading(page, 'Your Verdict')).toBeVisible()
  await expect(page.getByRole('textbox', { name: 'Note' })).toHaveAttribute(
    'placeholder',
    'What should change (optional when approving)',
  )
  await expect(page.getByRole('button', { name: 'Submit Review' })).toBeVisible()

  // Draft: the questions first, then cards with target, the text, counter, Reset and verdicts.
  await page.goto(`${svc.origin}/pages/fx-draft`)
  await expect(page.getByRole('heading', { level: 1, name: 'Push and Open the PR' })).toBeVisible()
  await expect(heading(page, 'Lower Trace Sampling on Lab-02')).toBeVisible()
  await expect(heading(page, 'Heads-Up to Systematic')).toBeVisible()
  await expect(main(page).getByText('PR Description', { exact: true })).toBeVisible()
  await expect(main(page).getByText('Slack Draft · #platform', { exact: true })).toBeVisible()
  // An editable draft opens as text, and Edit Text opens its editor, with Reset always there.
  for (const name of ['Lower Trace Sampling on Lab-02', 'Heads-Up to Systematic']) {
    await main(page).locator('section.draft', { has: named(page, name) }).getByRole('button', { name: 'Edit Text' }).click()
  }
  const editor = page.getByRole('textbox', { name: 'Text of Lower Trace Sampling on Lab-02' })
  await expect(editor).toBeVisible()
  const prText = (fixture('draft').data.drafts as { text: string }[])[0]?.text
  await expect(editor).toHaveValue(prText ?? 'missing')
  await expect(page.getByRole('textbox', { name: 'Text of Heads-Up to Systematic' })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Edit Text' })).toHaveCount(0)
  await expect(page.getByRole('button', { name: 'Reset to Agent Text' })).toHaveCount(2)
  await expect(main(page).getByText('141 / 4000')).toBeVisible()
  await expect(main(page).getByText('Created as a draft only; you send it.')).toBeVisible()
  await expect(page.getByRole('radio', { name: 'Approve', exact: true })).toHaveCount(2)
  await expect(page.getByRole('radio', { name: 'Change', exact: true })).toHaveCount(2)
  await expect(page.getByRole('radio', { name: 'Skip', exact: true })).toHaveCount(2)
  await expect(heading(page, 'Open the PR As')).toBeVisible()
  await expect(page.getByRole('radio', { name: 'I\'ll Send It Myself' })).toBeVisible()
  await expect(heading(page, 'Questions')).toHaveCount(0)
  // The questions come before the drafts.
  const order = await main(page).locator('h3').allTextContents()
  expect(order.indexOf('Open the PR As')).toBeLessThan(order.indexOf('Lower Trace Sampling on Lab-02'))
  const pr = main(page).locator('section', { has: named(page, 'Lower Trace Sampling on Lab-02') })
  await editor.fill('Shorter.')
  await expect(pr.getByText('8 / 4000')).toBeVisible()
  await pr.getByRole('button', { name: 'Reset to Agent Text' }).click()
  await expect(editor).toHaveValue(prText ?? 'missing')
  await expect(pr.getByText('141 / 4000')).toBeVisible()
  // The note for Change shows only once Change is picked.
  const changeNote = page.getByRole('textbox', { name: 'Note on Lower Trace Sampling on Lab-02' })
  await expect(changeNote).toHaveCount(0)
  await pr.getByRole('radio', { name: 'Change', exact: true }).check()
  await expect(changeNote).toHaveAttribute('placeholder', 'What should change? I’ll redraft it and ask again.')
  await expect(page.getByRole('button', { name: 'Submit Review' })).toBeVisible()

  // An editable Markdown draft opens rendered, with Edit Text and Show Rendered.
  await page.goto(`${svc.origin}/pages/fx-md-draft`)
  await expect(main(page).locator('strong', { hasText: 'bold' })).toBeVisible()
  const mdEditor = page.getByRole('textbox', { name: 'Text of Rendered First' })
  await expect(mdEditor).toHaveCount(0)
  await page.getByRole('button', { name: 'Edit Text' }).click()
  await expect(mdEditor).toHaveValue('Some **bold** words.')
  await mdEditor.fill('Some *new* words.')
  await page.getByRole('button', { name: 'Show Rendered' }).click()
  await expect(mdEditor).toHaveCount(0)
  await expect(main(page).locator('em', { hasText: 'new' })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Reset to Agent Text' })).toBeVisible()

  // Checks: the pass count, steps in order with their states, and the status.
  await page.goto(`${svc.origin}/pages/fx-checks`)
  await expect(page.getByRole('heading', { level: 1, name: 'Readback: Clock Plain HTTP on Lab-02' })).toBeVisible()
  await expect(main(page).getByText('2 of 4 passed')).toBeVisible()
  await expect(main(page).getByText('Running the live checks against trunk at `aad2b654`.')).toBeVisible()
  const steps = main(page).locator('.step-name')
  await expect(steps).toHaveText(['Flux Reconciled', 'Listener Present', 'Plain HTTP Returns 200', 'TV Display Check'])
  await expect(main(page).locator('.step-state')).toHaveText(['Pass', 'Pass', 'Running', 'Skipped'])
  await expect(main(page).getByText('Waived by the owner.')).toBeVisible()
  await expect(page.getByRole('button', { name: /^Submit/ })).toHaveCount(0)

  // Blocks: text, the callout, the table and the inputs, the toggle at its default.
  await page.goto(`${svc.origin}/pages/fx-blocks`)
  await expect(page.getByRole('heading', { level: 1, name: 'Which Training Run Do We Keep?' })).toBeVisible()
  await expect(main(page).getByRole('link', { name: 'Model refresh' })).toHaveAttribute('href', 'https://example.com/runs')
  await expect(main(page).getByText('Answer by 12/20/2026')).toBeVisible()
  await expect(main(page).locator('.blocks-page strong', { hasText: 'same' })).toBeVisible()
  await expect(main(page).locator('.callout')).toContainText('Run B stopped early after a disk alert.')
  await expect(main(page).locator('table.block-table caption')).toHaveText('Final numbers')
  await expect(page.getByRole('radio', { name: 'Run A' })).toBeEnabled()
  await expect(page.getByRole('radio', { name: 'Other' })).toBeEnabled()
  await expect(page.getByRole('checkbox', { name: 'GPU' })).toBeEnabled()
  await expect(page.getByRole('checkbox', { name: 'Train it further?' })).not.toBeChecked()
  await expect(page.getByRole('textbox', { name: 'Note' })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Send choices' })).toBeVisible()

  // Work: Waiting on You, In Progress and Done, with the Stale tag (staleHours 48).
  await page.goto(`${svc.origin}/pages/fx-work`)
  await expect(page.getByRole('heading', { level: 1, name: 'Work Status' })).toBeVisible()
  const section = (name: string) => main(page).locator('section', { has: named(page, name) })
  await expect(section('Waiting on You (1)').locator('.work-name')).toHaveText(['Visitor sign-in rollout'])
  // Merged alone is not done; an unreadable time sorts last and is Stale.
  await expect(section('In Progress (4)').locator('.work-name')).toHaveText([
    'Lab-02 trace sampling',
    'Merged Branch',
    'Retire CloudConsole',
    'Clockless Row',
  ])
  // Done is folded away; a done row with an unreadable time is past `doneDays`.
  const done = main(page).locator('details', { hasText: 'Done in the Last 14 Days (2)' })
  await expect(done.locator('.work-name').first()).toBeHidden()
  await done.getByText('Done in the Last 14 Days (2)').click()
  await expect(done.locator('.work-name')).toHaveText(['Old Spike', 'PTP grandmaster start gate'])
  await expect(done.locator('.work-name').first()).toBeVisible()
  const row = (name: string) => main(page).locator('li', { has: page.locator('.work-name', { hasText: name }) })
  await expect(row('Retire CloudConsole').getByText('Stale', { exact: true })).toBeVisible()
  await expect(row('Clockless Row').getByText('Stale', { exact: true })).toBeVisible()
  await expect(row('Visitor sign-in rollout').getByText(/Waiting on/)).toHaveCount(0)
  await expect(row('Lab-02 trace sampling').getByText('Waiting on CI')).toBeVisible()
  await expect(row('Lab-02 trace sampling').getByText('Stale', { exact: true })).toHaveCount(0)
  await expect(row('Lab-02 trace sampling').getByRole('link', { name: 'Lower Trace Sampling on Lab-02' })).toBeVisible()
  await expect(row('Visitor sign-in rollout').getByText('Review the plan and its two decisions.')).toBeVisible()
  await expect(row('Visitor sign-in rollout').getByRole('link', { name: 'Open Page' })).toHaveAttribute(
    'href',
    'http://127.0.0.1:4790/p/11791-plan',
  )
})

/**
 * Elements agent text must never become. On these pages the only SVG the app
 * draws itself is the icons of the page header's Message and Delete, and each
 * item's Comment; the test counts both on every page.
 */
const FOREIGN =
  'img, script, iframe, object, embed, svg:not(.page-head .head-row > button > svg.icon, .comment-tools > button > svg.icon)'

test('agent_html_in_fields_renders_as_text', async ({ page }) => {
  const problems = await watchForScript(page)
  const img = '<img src=x onerror=alert(1)>'
  const script = '<script>alert(1)</script>'
  const hostile = `${img} ${script}`
  // Listening, so the header's agent mark is a dot and draws no SVG.
  await listen(svc)
  await publish(svc, 'hostile', 'options', hostile, {
    summary: hostile,
    item: { name: hostile, url: 'https://example.com/' },
    questions: [
      {
        id: 'q',
        title: hostile,
        why: hostile,
        options: [{ id: 'a', name: hostile, summary: hostile, pros: [hostile], cons: [hostile], cost: hostile }],
      },
    ],
  })
  await publish(svc, 'hostile-checks', 'checks', 'Hostile Checks', { summary: hostile }, {
    status: hostile,
    order: ['s'],
    steps: { s: { name: hostile, state: 'fail', detail: hostile } },
  })
  await publish(svc, 'hostile-decisions', 'decisions', 'Hostile Decisions', {
    notePlaceholder: hostile,
    asks: [{ id: 'a', name: hostile, kind: hostile, change: hostile, reason: hostile, risk: hostile, choices: [hostile] }],
  })
  await publish(svc, 'hostile-plan', 'plan', 'Hostile Plan', {
    sections: [{ heading: hostile, body: hostile, questions: ['q'] }],
    questions: [{ id: 'q', title: hostile, why: hostile, options: [{ id: 'a', name: hostile }] }],
  })
  await publish(svc, 'hostile-draft', 'draft', 'Hostile Draft', {
    drafts: [
      { id: 'a', target: hostile, name: hostile, why: hostile, text: hostile },
      { id: 'b', target: hostile, name: hostile, why: hostile, text: hostile, editable: false },
      { id: 'c', target: hostile, name: hostile, text: hostile, markdown: true },
    ],
  })
  await publish(svc, 'hostile-work', 'work', 'Hostile Work', {}, {
    items: {
      w: {
        name: hostile,
        repo: hostile,
        stage: hostile,
        pr: { name: hostile, url: 'https://example.com/' },
        waitingOn: hostile,
        next: hostile,
        updated: '2026-12-02T15:40:00Z',
      },
    },
  })
  await publish(svc, 'hostile-result', 'options', 'Hostile Result', { questions: [] }, {
    status: hostile,
    result: { heading: hostile, text: hostile, rows: [{ name: hostile, outcome: hostile, note: hostile }] },
  })
  await pair(page, svc, '/pages/hostile')

  await expect(page.getByRole('heading', { level: 1 })).toHaveText(hostile)
  await expect(page.getByRole('radio', { name: hostile })).toBeVisible()
  // Title, item, summary, question (and its fieldset legend), why, option
  // name, its summary, pro, con and cost all show the text as typed.
  expect(await occurrences(page, hostile)).toBe(11)
  await expect(main(page).locator(FOREIGN)).toHaveCount(0)
  await expect(page.locator('.page-head .head-row > button > svg.icon')).toHaveCount(2)
  // One icon each: the summary, the question and its option.
  await expect(page.locator('.comment-tools svg')).toHaveCount(3)

  await page.goto(`${svc.origin}/pages/hostile-checks`)
  await expect(page.getByRole('heading', { level: 1, name: 'Hostile Checks' })).toBeVisible()
  // Summary, status, step name and detail.
  expect(await occurrences(page, hostile)).toBe(4)
  await expect(main(page).locator(FOREIGN)).toHaveCount(0)
  await expect(page.locator('.page-head .head-row > button > svg.icon')).toHaveCount(2)
  // The summary and the step.
  await expect(page.locator('.comment-tools svg')).toHaveCount(2)

  // Every other drawn field, at least once each (fieldset legends repeat some). Last, the comment
  // icons, exactly: one for each item that takes comments.
  const atLeast: [string, string, number, number][] = [
    // One change.
    ['hostile-decisions', 'Hostile Decisions', 7, 1],
    // A section, a question and its option.
    ['hostile-plan', 'Hostile Plan', 5, 3],
    // Three drafts.
    ['hostile-draft', 'Hostile Draft', 10, 3],
    // Rows of the Work Status board take none.
    ['hostile-work', 'Hostile Work', 6, 0],
    // The result.
    ['hostile-result', 'Hostile Result', 6, 1],
  ]
  for (const [id, title, fields, icons] of atLeast) {
    await page.goto(`${svc.origin}/pages/${id}`)
    await expect(page.getByRole('heading', { level: 1, name: title })).toBeVisible()
    expect(await occurrences(page, hostile)).toBeGreaterThanOrEqual(fields)
    await expect(main(page).locator(`${FOREIGN}, [onerror]`)).toHaveCount(0)
    await expect(page.locator('.page-head .head-row > button > svg.icon')).toHaveCount(2)
    await expect(page.locator('.comment-tools svg')).toHaveCount(icons)
  }
  await page.goto(`${svc.origin}/pages/hostile-draft`)
  await page.getByRole('button', { name: 'Edit Text' }).first().click()
  await expect(page.getByRole('textbox', { name: `Text of ${hostile}` }).first()).toHaveValue(hostile)

  expect(await problems()).toEqual([])
})

test('markdown_javascript_link_is_plain_text', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'js-link', 'options', 'A Page With a Bad Link', {
    summary: 'Do not [click](javascript:alert(1)) but [read](https://example.com/read).',
    questions: [],
  })
  await pair(page, svc, '/pages/js-link')
  await expect(page.getByRole('heading', { level: 1, name: 'A Page With a Bad Link' })).toBeVisible()
  await expect(main(page).getByText('click')).toBeVisible()
  await expect(main(page).getByRole('link', { name: 'click' })).toHaveCount(0)
  await expect(main(page).getByRole('link', { name: 'read' })).toHaveAttribute('href', 'https://example.com/read')
  await expect(main(page).locator('[href^="javascript" i]')).toHaveCount(0)
  await main(page).getByText('click').click()
  expect(await problems()).toEqual([])
})

test('closed_page_shows_result_and_disables_choices', async ({ page }) => {
  await publishFixture(svc, 'to-close', fixture('options'))
  await pair(page, svc, '/pages/to-close')
  await expect(page.getByRole('radio', { name: 'Direct AWS Read' })).toBeEnabled()
  await expect(page.getByRole('button', { name: 'Submit Decisions' })).toBeEnabled()
  await page.evaluate(() => {
    ;(window as unknown as { __aoMark: number }).__aoMark = 1
  })

  await patchState(svc, 'to-close', {
    closed: true,
    status: 'Applied.',
    result: {
      heading: 'What Happened',
      text: 'Went with **the library**.',
      rows: [
        { name: 'Lab-03 secrets PR', url: 'https://example.com/pr/12', outcome: 'Merged', note: 'Squashed.' },
        { name: 'Readback', outcome: 'Not Applied' },
        { name: 'Slack draft', outcome: 'Deferred' },
        { name: 'Odd row', outcome: 'Sideways' },
      ],
    },
  })

  // Shown live, without a reload.
  await expect(heading(page, 'What Happened')).toBeVisible()
  expect(await page.evaluate(() => (window as unknown as { __aoMark?: number }).__aoMark)).toBe(1)
  await expect(main(page).locator('strong', { hasText: 'the library' })).toBeVisible()
  await expect(main(page).getByRole('link', { name: 'Lab-03 secrets PR' })).toHaveAttribute('href', 'https://example.com/pr/12')
  // Outcome words coloured as the kit colours them.
  await expect(main(page).locator('.outcome', { hasText: 'Merged' })).toHaveClass(/\bok\b/)
  await expect(main(page).locator('.outcome', { hasText: 'Not Applied' })).toHaveClass(/\bbad\b/)
  await expect(main(page).locator('.outcome', { hasText: 'Deferred' })).toHaveClass(/\bwarn\b/)
  await expect(main(page).locator('.outcome', { hasText: 'Sideways' })).not.toHaveClass(/\b(ok|bad|warn)\b/)
  await expect(main(page).getByText('Squashed.')).toBeVisible()
  await expect(main(page).getByText('Applied.')).toBeVisible()
  await expect(main(page).getByText('Closed', { exact: true })).toBeVisible()
  const radios = page.getByRole('radio')
  await expect(radios).toHaveCount(6)
  for (const radio of await radios.all()) await expect(radio).toBeDisabled()
  await expect(page.getByRole('textbox', { name: 'Note' })).toBeDisabled()
  await expect(page.getByRole('button', { name: 'Submit Decisions' })).toBeDisabled()
})

// Open the page's session (add-open-in-claude): the control at the end of the made-by line.

/** A desktop session's id, as its hooks report it, and the line the opener gets for it. */
const HOST_REF = 'local_e2e-header'
const OPEN_LINE = `open location "claude://claude.ai/epitaxy/${HOST_REF}"`
const madeBy = (page: Page) => main(page).locator('.made-by')
const openControl = (page: Page) => madeBy(page).getByRole('button', { name: 'Open in Claude', exact: true })
const scrollY = (page: Page) => page.evaluate(() => window.scrollY)

/** Publishes the options fixture as `p`, long enough to scroll, and opens it 30 px down. */
async function openScrolled(page: Page): Promise<void> {
  await page.setViewportSize({ width: 1280, height: 400 })
  await publishFixture(svc, 'p', fixture('options'))
  await pair(page, svc, '/pages/p')
  await expect(madeBy(page)).toBeVisible()
  await page.evaluate(() => window.scrollTo(0, 30))
  await expect.poll(() => scrollY(page)).toBe(30)
}

test('header_opens_the_session', async ({ page }) => {
  await hook(svc, SESSION, 'start', undefined, undefined, HOST_REF)
  await listen(svc)
  await openScrolled(page)
  await expect(madeBy(page)).toHaveText(/^By alpha · Idle · changed .+ · Open in Claude$/)
  await expect(openControl(page).locator('svg')).toHaveAttribute('aria-hidden', 'true')

  const replied = page.waitForResponse((r) => r.url() === `${svc.origin}/api/pages/p/open-session`)
  await openControl(page).click()
  expect(await (await replied).json()).toEqual({ opened: true })
  expect(opened(svc)).toEqual([OPEN_LINE])

  // Nothing else moves, and success says nothing.
  await expect(openControl(page)).toBeFocused()
  await expect(main(page).getByRole('alert')).toHaveCount(0)
  expect(page.url()).toBe(`${svc.origin}/pages/p`)
  expect(await scrollY(page)).toBe(30)
})

test('taken_over_page_keeps_focus_on_its_control', async ({ page }) => {
  await hook(svc, SESSION, 'start', undefined, undefined, HOST_REF)
  await publish(svc, 'p', 'checks', 'Changes Hands')
  await pair(page, svc, '/pages/p')
  await openControl(page).click()
  await expect.poll(() => opened(svc)).toEqual([OPEN_LINE])

  // The app comes forward: the window loses focus, and the button stays the document's.
  await openControl(page).evaluate((b) => b.dispatchEvent(new FocusEvent('blur')))
  await publish(svc, 'p', 'checks', 'Changes Hands', {}, undefined, 'e2e-terminal')
  await expect(openControl(page)).toHaveAttribute('aria-disabled', 'true')
  await expect(openControl(page)).toBeFocused()
  await page.keyboard.press('Enter')
  await page.waitForTimeout(300)
  expect(opened(svc)).toEqual([OPEN_LINE])

  await page.keyboard.press('Tab')
  await expect(openControl(page)).toHaveCount(0)
})

test('header_has_no_control_without_a_link', async ({ page }) => {
  await hook(svc, SESSION, 'start')
  await listen(svc)
  await publish(svc, 'p', 'checks', 'From a Terminal')
  await pair(page, svc, '/pages/p')
  await expect(madeBy(page)).toHaveText(/^By alpha · Idle · changed (just now|\d+ min ago)$/)
  await expect(madeBy(page).getByRole('button')).toHaveCount(0)
})

test('header_says_when_opening_fails', async ({ page }) => {
  await hook(svc, SESSION, 'start', undefined, undefined, HOST_REF)
  await publish(svc, 'p', 'checks', 'From the Desktop')
  await pair(page, svc, '/pages/p')

  failOpening(svc, true)
  await openControl(page).click()
  await expect(madeBy(page).getByRole('alert')).toHaveText('Not opened (open_failed)')
  await expect(openControl(page)).toBeFocused()

  failOpening(svc, false)
  await page.keyboard.press('Enter')
  await expect.poll(() => opened(svc)).toEqual([OPEN_LINE, OPEN_LINE])
  await expect(main(page).getByRole('alert')).toHaveCount(0)
  await expect(openControl(page)).toBeFocused()
})

test('control_appears_when_the_session_reports', async ({ page }) => {
  await hook(svc, SESSION, 'start')
  await openScrolled(page)
  await expect(openControl(page)).toHaveCount(0)
  await page.evaluate(() => {
    ;(window as unknown as { __aoMark: number }).__aoMark = 1
  })
  const message = main(page).getByRole('button', { name: 'Message', exact: true })
  await message.evaluate((el: HTMLElement) => el.focus({ preventScroll: true }))

  await hook(svc, SESSION, 'stop_idle', undefined, undefined, HOST_REF)
  await expect(openControl(page)).toBeVisible()
  await expect(message).toBeFocused()
  expect(await scrollY(page)).toBe(30)
  expect(await page.evaluate(() => (window as unknown as { __aoMark?: number }).__aoMark)).toBe(1)
})
