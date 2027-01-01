// Check generated links, including the rustdoc anchors outside Starlight.
import assert from 'node:assert/strict'
import { existsSync, globSync, readFileSync, statSync } from 'node:fs'
import { dirname, resolve, sep } from 'node:path'
import { guidePages, repository, site, source } from './guide.mjs'
import { inspectHtml } from './html.mjs'
import { versions } from './releases.mjs'
import { declarations } from './typescript.mjs'

const read = path => readFileSync(path, 'utf8')
const parsed = new Map()
const document = path => {
  if (!parsed.has(path)) parsed.set(path, inspectHtml(read(path)))
  return parsed.get(path)
}
const dist = resolve('dist')
assert(read('dist/sitemap-index.xml').includes('<loc>' + site), 'Unexpected sitemap origin')
const pages = guidePages()
const index = 'dist/llms.txt'
const listed = [...read(index).matchAll(/\]\(([^)]+\/index\.md)\)/g)].map(match => match[1])
assert.deepEqual(listed.toSorted(), [...pages.keys()].map(url => url + 'index.md').toSorted(), index)
const generated = [index]
const history = read('dist/releases/index.md')
for (const version of versions()) {
  assert(history.includes('](' + version + '/index.md)'), 'Missing release in history: ' + version)
  assert(read('dist/releases/' + version + '/index.md').startsWith('# Bokeh Contour ' + version + '\n'))
}
for (const [url, page] of pages) {
  const html = document(page)
  assert(html.canonicals.includes(url), page + ' has an unexpected canonical URL')
  assert.deepEqual(html.markdown, [url + 'index.md'], page)
  assert.deepEqual(html.indexes, [site + 'llms.txt'], page)
  const file = page.replace(/\.html$/, '.md')
  const blocks = [...read(file).matchAll(/^```[^\n]*\n([\s\S]*?)\n```$/gm)].map(match => match[1])
  assert.deepEqual(blocks, html.examples, 'Examples differ in ' + file)
  generated.push(file)
}

// Fail when a new public declaration has no entry in the reference.
const signatures = document('dist/typescript-api/index.html').examples
for (const [name, declaration] of declarations) {
  assert(signatures.some(code => code.includes(declaration)), 'Missing TypeScript API entry: ' + name)
}

// Include relative links and rustdoc pages so moving tutorial content cannot
// leave a stale link hidden outside the guide's root-relative navigation.
const documents = [...globSync('dist/**/*.html')]
const anchors = new Map()

function checkSiteLink(page, url) {
  if (url.origin !== site.origin) return
  const pathname = decodeURIComponent(url.pathname)
  assert(pathname.startsWith(site.pathname), page + ' links outside the project base: ' + url)
  const { hash } = url
  let target = resolve(dist, pathname.slice(site.pathname.length))
  assert(target === dist || target.startsWith(dist + sep), page + ' links outside the distribution: ' + url)
  if (existsSync(target) && statSync(target).isDirectory()) target = resolve(target, 'index.html')
  assert(existsSync(target), page + ' links to missing ' + target)
  if (hash) {
    if (!anchors.has(target)) {
      anchors.set(target, document(target).ids)
    }
    const ids = anchors.get(target)
    const range = target.startsWith(resolve('dist/api/src') + sep) && hash.match(/^#(\d+)-(\d+)$/)
    const sourceRange = range && ids.has(range[1]) && ids.has(range[2])
    assert(sourceRange || ids.has(hash.slice(1)) || ids.has(decodeURIComponent(hash.slice(1))), page + ' links to ' + url)
  }
}

for (const page of documents) {
  const base = new URL(page.slice('dist/'.length), site)
  // Canonicals are metadata, including the framework's synthetic /404/ route.
  for (const attribute of document(page).links) {
    checkSiteLink(page, new URL(attribute, base))
  }
}

// Repository entry points must also work before the site is published.
const markdown = [...generated, '../README.md', '../CONTRIBUTING.md', '../wasm/ABI.md', '../rust/README.md', '../python/README.md', '../benchmarks/README.md', '../typescript/README.md',
  ...globSync('../rust/docs/*.md'), ...globSync('../demos/**/*.md')]
for (const page of markdown) {
  for (const [, raw] of read(page).matchAll(/\]\(([^\s)]+)(?:\s+"[^"]*")?\)/g)) {
    if (/^https?:/i.test(raw) && new URL(raw).origin === site.origin) {
      checkSiteLink(page, new URL(raw))
      continue
    }
    const repositoryLink = [source, repository + '/blob/main/'].find(prefix => raw.startsWith(prefix))
    const link = repositoryLink ? raw.slice(repositoryLink.length) : raw
    if (!repositoryLink && (/^[a-z]+:/i.test(link) || link.startsWith('/'))) continue
    const [route, hash] = link.split('#')
    const path = route.split('?')[0]
    const target = path ? resolve(repositoryLink ? '..' : dirname(page), decodeURIComponent(path)) : resolve(page)
    assert(existsSync(target), page + ' links to missing ' + target)
    if (hash && target.endsWith('.md')) {
      const counts = new Map()
      const ids = new Set([...read(target).matchAll(/^#{1,6} (.+)$/gm)].map(([, heading]) => {
        const slug = heading.toLowerCase().replace(/\[([^\]]+)\]\([^)]+\)/g, '$1')
          .replace(/[^\p{L}\p{N}_ -]/gu, '').replaceAll(' ', '-')
        const count = counts.get(slug) ?? 0
        counts.set(slug, count + 1)
        return slug + (count ? '-' + count : '')
      }))
      assert(ids.has(hash), page + ' links to missing heading ' + raw)
    }
  }
}

// A stale offline demo could otherwise pass while exercising a different kernel.
const root = 'dist/api/contour/'
const demo = read(root + 'wasm.html')
assert(demo.includes('<!-- Demo licensing notices\n' + read(root + 'demo-licenses.txt') + '\n-->'), 'Missing demo license notices')
for (const [id, filename, target] of [
  ['kernel', 'contour.wasm', 'target'],
  ['mesher', 'contour_demo_mesher.wasm', 'target/mesher'],
]) {
  const embedded = demo.match(new RegExp('id="' + id + '">([^<]+)</script>'))
  assert(embedded, 'Missing embedded WebAssembly: ' + id)
  const module = readFileSync(root + filename)
  assert.deepEqual(Buffer.from(embedded[1], 'base64'), module)
  assert.deepEqual(module, readFileSync('../' + target + '/wasm32-unknown-unknown/release/' + filename))
}
console.log('Checked', pages.size, 'guide routes and Markdown copies, llms.txt, links in', documents.length, 'HTML pages and both embedded WebAssembly modules')
