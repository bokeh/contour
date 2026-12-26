// Execute the exact raw-Wasm programs displayed in the guide.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { gridExample, quickstartExample, trianglesExample } from './wasm.mjs'

const bytes = readFileSync(new URL('../../target/wasm32-unknown-unknown/release/contour.wasm', import.meta.url))
const simple = await quickstartExample(bytes)
assert.deepEqual([...simple.line], [0.5, 1, 0.5, 0])
assert.deepEqual([...simple.band], [0.25, 1, 0.25, 0, 0.75, 0, 0.75, 1, 0.25, 1])
const { first, next } = await gridExample(bytes)
assert.deepEqual([...first], [0.5, 1, 0.5, 0])
assert.deepEqual([...next], [0, 0.5, 1, 0.5])
const out = await trianglesExample(bytes)
assert.deepEqual([...out.paths], [0, 3, 6])
assert.deepEqual([...out.levels], [0, 1, 2])
assert.deepEqual([...out.rings], [0, 7])
assert.deepEqual([...out.polygons], [0, 1])
assert.deepEqual([...out.bands], [0, 1])
assert.deepEqual(out.fills.subarray(0, 2), out.fills.subarray(-2))
assert.equal(out.lines.length, 12)
assert.equal(out.fills.length, 14)
const fetch = globalThis.fetch
try {
    // Run the browser entry point with its exact relative module URL.
    globalThis.fetch = async url => {
        assert.equal(url.href, new URL('./contour.wasm', import.meta.url).href)
        return new Response(bytes)
    }
    const browser = await import('./wasm-browser.mjs')
    assert.deepEqual(browser.grid, { first, next })
    assert.deepEqual(browser.triangles, out)
} finally {
    globalThis.fetch = fetch
}
console.log('Checked raw-Wasm guide examples')
