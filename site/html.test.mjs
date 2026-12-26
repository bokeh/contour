import assert from 'node:assert/strict'
import { test } from 'node:test'
import { inspectHtml } from './html.mjs'

test('script text stays text across casing and accepted closing-tag forms', () => {
  for (const end of ['</script>', '</script >', '</script\t>', '</ScRiPt\n>', '</script data-example>']) {
    const html = `<SCRIPT src="module.mjs">const example = '<a href="example" id="example">'${end}<a href="real" id="real">Link</a>`
    const page = inspectHtml(html)
    assert.deepEqual(page.links, ['module.mjs', 'real'], end)
    assert.deepEqual([...page.ids], ['real'], end)
  }
})

test('HTML attributes support quoting, casing and one entity decoding pass', () => {
  const page = inspectHtml(`<A HREF='#a&amp;amp;b' ID="a&amp;amp;b">Link</A><img src=image.webp>`)
  assert.deepEqual(page.links, ['#a&amp;b', 'image.webp'])
  assert.deepEqual([...page.ids], ['a&amp;b'])
})

test('canonical metadata is separate from links that need validation', () => {
  const page = inspectHtml('<link rel="alternate CANONICAL" href="https://example.org/404/"><script src="actual.mjs"></script>')
  assert.deepEqual(page.canonicals, ['https://example.org/404/'])
  assert.deepEqual(page.links, ['actual.mjs'])
})

test('comments and style text do not introduce links or anchors', () => {
  const page = inspectHtml(`<!-- <a href="comment" id="comment"> --><style>a::before { content: '<a href="style" id="style">' }</style>`)
  assert.deepEqual(page.links, [])
  assert.equal(page.ids.size, 0)
})
