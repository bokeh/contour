import assert from 'node:assert/strict'
import { test } from 'node:test'
import { releasePage, versions } from './releases.mjs'

test('release history sorts versions numerically and leaves out working notes', () => {
  const files = ['0.2.9.md', 'unreleased.md', '0.10.0.md', '0.2.11.md', '1.0.0.md']
  assert.deepEqual(versions(files), ['1.0.0', '0.10.0', '0.2.11', '0.2.9'])
  assert.throws(() => versions(['0.1.0-rc.1.md']))
})

test('release history uses the summary and the detail page keeps the guide links local', () => {
  const source = '# Bokeh Contour 1.2.3\n\n2026-02-03\n\nFaster grids.\n\n[Example](https://contour.bokeh.org/quickstart/)'
  const { entry, page } = releasePage('1.2.3', source)
  assert.equal(entry, '## [1.2.3](./1.2.3/)\n\n2026-02-03\n\nFaster grids.')
  assert(page.includes('[Example](../../quickstart/)'))
  assert(page.includes('https://github.com/bokeh/contour/releases/tag/v1.2.3'))
  const preview = releasePage('1.2.3', source.replace('2026-02-03', 'Unreleased'))
  assert(preview.entry.includes('Unreleased'))
  assert(!preview.page.includes('/releases/tag/'))
  assert.throws(() => releasePage('1.2.4', source))
  assert.throws(() => releasePage('1.2.3', source.replace('02-03', '02-30')))
})
