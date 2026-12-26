import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'

const bytes = readFileSync('target/mesher/wasm32-unknown-unknown/release/contour_demo_mesher.wasm')
const module = new WebAssembly.Module(bytes)
assert.deepEqual(WebAssembly.Module.imports(module), [])
assert.deepEqual(WebAssembly.Module.exports(module).map(item => item.name).toSorted(), ['memory', 'remesh'])
const {memory, remesh} = new WebAssembly.Instance(module).exports
for (const source of [[18, 10], [-35, 20], [9, 0], [49, 34], [-49, -34], [18, 10]]) {
  const ptr = remesh(...source)
  assert(ptr > 0)
  const d = new Uint32Array(memory.buffer, ptr, 6)
  const x = new Float64Array(memory.buffer, d[0], d[1])
  const y = new Float64Array(memory.buffer, d[2], d[3])
  const faces = new Uint32Array(memory.buffer, d[4], d[5]*3)
  assert.equal(x.length, y.length)
  let area = 0
  for (let i = 0; i < faces.length; i += 3) {
    const [a, b, c] = faces.subarray(i, i+3)
    assert(Math.max(a, b, c) < x.length)
    const cross = (x[b]-x[a])*(y[c]-y[a]) - (y[b]-y[a])*(x[c]-x[a])
    assert(cross > 0)
    area += cross/2
  }
  let rim = 0
  while (rim < x.length && Math.abs(Math.hypot(x[rim], y[rim])-8) < 1e-10) rim++
  assert(rim >= 48)
  assert(Math.abs(area - (7000-rim*32*Math.sin(2*Math.PI/rim))) < 1e-8)
}
const ptr = remesh(18, 10)
const before = new Uint32Array(memory.buffer, ptr, 6).slice()
const previousX = new Float64Array(memory.buffer, before[0], before[1]).slice()
for (const source of [[NaN, 10], [10, Infinity], [0, 0], [50, 10], [10, 35]]) assert.equal(remesh(...source), 0)
assert.deepEqual(new Uint32Array(memory.buffer, ptr, 6), before)
assert.deepEqual(new Float64Array(memory.buffer, before[0], before[1]), previousX)
assert(remesh(18, 10) > 0)
console.log('Checked demo mesher exports, source bounds, geometry, bore and reuse')
