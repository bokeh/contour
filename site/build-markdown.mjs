import assert from 'node:assert/strict'
import { readFileSync, writeFileSync } from 'node:fs'
import { guidePages, repository, revision, sidebar, site } from './guide.mjs'
import { renderGuide } from './markdown.mjs'
import { versions } from './releases.mjs'

const pages = guidePages()
const titles = new Map()
for (const [url, file] of pages) {
  const { title, markdown } = renderGuide(readFileSync(file, 'utf8'), url, pages)
  titles.set(url, title)
  writeFileSync(file.replace(/\.html$/, '.md'), markdown)
}

const index = [
  '# ' + titles.get(site.href),
  '',
  '> Contour lines and filled bands on grids and triangular meshes in Rust, TypeScript, Python and WebAssembly.',
  '',
  '[Source revision](' + repository + '/tree/' + revision + ')',
  '',
]
// The sidebar links to the history once. Agents can also open each version directly.
for (const entry of sidebar) {
  if (entry.items) index.push('', '## ' + entry.label, '')
  const items = [...(entry.items ?? [entry])]
  if (items.includes('releases')) items.push(...versions().map(version => 'releases/' + version))
  for (const item of items) {
    const route = typeof item === 'string' ? item + '/' : item.link.slice(1)
    const url = new URL(route, site)
    assert(!url.hash && !url.search, 'Expected a whole page in the sidebar: ' + route)
    if (titles.has(url.href)) {
      index.push('- [' + (item.label ?? titles.get(url.href)) + '](' + url + 'index.md)')
    } else {
      assert(item.label, 'Missing guide page for ' + route)
      index.push('- [' + item.label + ' (HTML)](' + url + ')')
    }
  }
}
writeFileSync('dist/llms.txt', index.join('\n') + '\n')
