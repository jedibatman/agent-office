// @vitest-environment node
// Keeps the repo's issue forms, pull request template and docs in step
// (add-issue-parity D6). It lives here because the web tests run on every
// change and already have a YAML parser.
import { readFileSync, readdirSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'
import { parse } from 'yaml'

const ROOT = fileURLToPath(new URL('../../..', import.meta.url))
const read = (path: string) => readFileSync(join(ROOT, path), 'utf8')

interface Field {
  type: string
  id?: string
  attributes: { label?: string; description?: string; value?: string; options?: string[]; multiple?: boolean }
  validations?: { required?: boolean }
}
interface Form {
  name: string
  description: string
  labels: string[]
  body: Field[]
}

const TEMPLATES = '.github/ISSUE_TEMPLATE'
const form = (file: string) => parse(read(`${TEMPLATES}/${file}`)) as Form

/**
 * Each form's label and fields: [id, control, required]. The file names and
 * ids are a contract: a link can fill a form's text fields by id
 * (add-issue-parity D2).
 */
const FORMS: Record<string, { name: string; label: string; fields: [string, string, boolean][] }> = {
  'bug.yml': {
    name: 'Bug Report',
    label: 'bug',
    fields: [
      ['what-happened', 'textarea', true],
      ['how-to-see-it', 'textarea', true],
      ['expected', 'textarea', false],
      ['version', 'input', false],
      ['area', 'dropdown', true],
      ['evidence', 'textarea', false],
    ],
  },
  'request.yml': {
    name: 'Request',
    label: 'enhancement',
    fields: [
      ['problem', 'textarea', true],
      ['want', 'textarea', false],
      ['done', 'textarea', false],
      ['area', 'dropdown', true],
    ],
  },
}

/** The rows of the first table in `markdown` whose header row is `header`, as cells. */
function tableRows(markdown: string, header: string): string[][] {
  const lines = markdown.split('\n').map((l) => l.trim())
  const at = lines.indexOf(header)
  if (at < 0) throw new Error(`no table with the header ${header}`)
  const end = lines.findIndex((l, i) => i > at && !l.startsWith('|'))
  return lines.slice(at + 2, end < 0 ? undefined : end).map((l) =>
    l
      .slice(1, -1)
      .split('|')
      .map((c) => c.trim()),
  )
}

describe('the issue forms', () => {
  it('issue_forms_parse_and_require_their_fields', () => {
    expect(readdirSync(join(ROOT, TEMPLATES)).sort()).toEqual(['bug.yml', 'config.yml', 'request.yml'])
    for (const [file, want] of Object.entries(FORMS)) {
      const got = form(file)
      expect(got.name, file).toBe(want.name)
      expect(got.description, file).toMatch(/\S/)
      expect(got.labels, file).toEqual([want.label])
      const fields = got.body.filter((f) => f.type !== 'markdown')
      expect(
        fields.map((f) => [f.id, f.type, f.validations?.required === true]),
        file,
      ).toEqual(want.fields)
      for (const f of fields) {
        expect(f.attributes.label, `${file} ${f.id}`).toMatch(/\S/)
        expect(f.attributes.description, `${file} ${f.id}`).toMatch(/\S/)
      }
    }
  })

  it('issue_form_areas_match_the_docs_table', () => {
    const rows = tableRows(read('docs/development.md'), '| Area | Capabilities |')
    const areas = rows.map(([area]) => area)
    for (const file of Object.keys(FORMS)) {
      const area = form(file).body.find((f) => f.id === 'area')
      expect(area?.attributes.options, file).toEqual(areas)
      expect(area?.attributes.multiple ?? false, file).toBe(false)
    }
    const mapped = rows.flatMap(([, capabilities]) => [...(capabilities ?? '').matchAll(/`([^`]+)`/g)].map((m) => m[1]))
    const specs = readdirSync(join(ROOT, 'openspec/specs'), { withFileTypes: true })
      .filter((e) => e.isDirectory())
      .map((e) => e.name)
    // Sorted lists, not sets, so a capability mapped twice fails too.
    expect(mapped.sort()).toEqual(specs.sort())
  })

  it('issue_config_turns_off_blank_issues', () => {
    const config = parse(read(`${TEMPLATES}/config.yml`)) as {
      blank_issues_enabled: boolean
      contact_links: { name: string; url: string; about: string }[]
    }
    expect(config.blank_issues_enabled).toBe(false)
    const advisories = read('SECURITY.md').match(/https:\/\/github\.com\/\S+\/security\/advisories\/new/)?.[0]
    expect(advisories).toBeDefined()
    expect(config.contact_links.map((l) => l.url)).toEqual([advisories])
    expect(config.contact_links[0]?.name).toMatch(/\S/)
    expect(config.contact_links[0]?.about).toMatch(/\S/)
  })
})

describe('the pull request template', () => {
  it('pr_template_has_the_workflow_sections', () => {
    const template = read('.github/pull_request_template.md')
    expect(template.match(/^## .+$/gm)).toEqual([
      '## What Changed',
      '## OpenSpec Change',
      '## How It Was Tested',
      '## Not in This Change',
      '## After Merge',
    ])
    const section = template.split('## OpenSpec Change')[1]?.split('\n## ')[0]
    expect(section).toMatch(/^Closes #/m)
  })
})
