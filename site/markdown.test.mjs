import assert from 'node:assert/strict'
import { test } from 'node:test'
import { renderGuide } from './markdown.mjs'

const root = 'https://example.org/'
const url = root + 'recipes/triangles/'
const pages = new Set([url, root + 'quickstart/', root + 'webassembly/', root + 'webassembly-demo/', root + 'typescript-demo/'])

function render(body) {
  const html = '<nav>Sidebar</nav><h1>Triangles</h1><div class="sl-markdown-content">' + body + '</div>'
  return renderGuide(html, url, pages).markdown
}

test('hidden tabs and collapsed examples retain language, indentation and blank lines', () => {
  const markdown = render(`
    <p data-html-only>Choose a language</p>
    <ul role="tablist"><li><a role="tab" id="js">Raw Wasm</a></li></ul>
    <div role="tabpanel" hidden aria-labelledby="js"><details>
      <summary>Setup</summary>
      <pre data-language="js"><code><div class="ec-line">if (a &lt; b) {</div><div class="ec-line">
</div><div class="ec-line">  <span>run()</span></div><div class="ec-line">}</div></code></pre>
      <button>Copy</button>
    </details></div><script>ignore()</script>`)
  assert.equal(markdown, [
    '# Triangles', '[HTML version](' + url + ')', '**Raw Wasm**', '**Setup**',
    '```js\nif (a < b) {\n\n  run()\n}\n```\n',
  ].join('\n\n'))
})

test('nested guides link to Markdown while interactive links and downloads stay on the site', () => {
  const markdown = render(`
    <p><a href="/quickstart/#trace-one-line">Trace</a>
    <a href="../../webassembly/">Guide</a>
    <a href="../../webassembly-demo/?scene=plate">Plate</a>
    <a href="../../webassembly-demo/">Demo</a>
    <a href="../../typescript-demo/">Islands</a>
    <a href="../../api/contour/contour.wasm">Download</a></p>
    <figure id="plot" data-markdown-link="Compare">Controls</figure>`)
  assert(markdown.includes('[Trace](../../quickstart/index.md#trace-one-line)'))
  assert(markdown.includes('[Guide](../../webassembly/index.md)'))
  assert(markdown.includes('[Plate](' + root + 'webassembly-demo/?scene=plate)'))
  assert(markdown.includes('[Demo](' + root + 'webassembly-demo/)'))
  assert(markdown.includes('[Islands](' + root + 'typescript-demo/)'))
  assert(markdown.includes('[Download](' + root + 'api/contour/contour.wasm)'))
  assert(markdown.includes('[Compare](' + url + '#plot)'))
})

test('reference tables preserve inline code and escape cell separators', () => {
  const markdown = render(`<table>
    <tr><th>Buffer</th><th>Meaning</th></tr>
    <tr><td><code>levels</code></td><td>lines | fills</td></tr>
  </table>`)
  assert(markdown.includes('| Buffer | Meaning |\n| --- | --- |\n| `levels` | lines \\| fills |'))
})
