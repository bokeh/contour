import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import { ContourError, Engine } from '@bokeh/contour'

const axes = { x: [0, 1], y: [0, 1] }
const field = [0, 1, 0, 1]
const levels = [0.25, 0.75]
const mesh = { x: [0, 2, 0, 3], y: [0, 0, 1, 2], triangles: [[0, 1, 3], [0, 3, 2]] }
const error = code => e => e instanceof ContourError && e.code === code
const withLength = (values, length) => Object.defineProperty(values, 'length', { value: length })

test('the package embeds exactly the workspace release module', async () => {
  const entry = import.meta.resolve('@bokeh/contour')
  const { default: binary } = await import(new URL('kernel.js', entry))
  const wasm = readFileSync('../target/wasm32-unknown-unknown/release/contour.wasm')
  assert.deepEqual(Buffer.from(binary, 'base64'), wasm)
  assert.deepEqual(readFileSync(new URL('LICENSE.txt', entry)), readFileSync('../LICENSE.txt'))
})

test('grid lines and fills use point offsets and closed rings', () => {
  const grid = Engine.grid(axes)
  assert.deepEqual(grid.contours(field, levels), {
    lines: Float64Array.of(0.25, 1, 0.25, 0, 0.75, 1, 0.75, 0),
    paths: Uint32Array.of(0, 2, 4),
    levels: Uint32Array.of(0, 1, 2),
    fills: Float64Array.of(0.25, 1, 0.25, 0, 0.75, 0, 0.75, 1, 0.25, 1),
    rings: Uint32Array.of(0, 5),
    polygons: Uint32Array.of(0, 1),
    bands: Uint32Array.of(0, 1),
  })
  const single = grid.contours(field, [0.5])
  assert.deepEqual([...single.lines], [0.5, 1, 0.5, 0])
  assert.equal(single.fills.length, 0)
  for (const key of ['rings', 'polygons', 'bands']) assert.deepEqual([...single[key]], [0])
  const fills = grid.contours(field, [-Infinity, Infinity], 'fills')
  assert.equal(fills.lines.length, 0)
  assert.deepEqual([...fills.levels], [0])
  assert.deepEqual([...fills.paths], [0])
  assert.deepEqual([...fills.bands], [0, 1])
})

test('axis and row-major matrix coordinates can be combined', () => {
  const x = Float64Array.of(0, 2, 1, 3)
  const g = Engine.grid({ x, nx: 2, y: [0, 1] })
  x.fill(100)
  const out = g.contours(new Float32Array(field), [-1, 0.5, 2], 'lines')
  assert.deepEqual([...out.lines], [2, 1, 1, 0])
  assert.deepEqual([...out.levels], [0, 0, 1, 1])
  const full = Engine.grid({ x: [0, 2, 1, 3], y: [0, 0, 1, 1], nx: 2, ny: 2 })
  assert.deepEqual(full.contours(field, [-1, 0.5, 2], 'lines'), out)
})

test('a rectangular grid keeps the row stride with a full y matrix', () => {
  const y = [0, 1, 2, 3, 4, 5]
  const g = Engine.grid({ x: [0, 1, 2], y, ny: 2 })
  const out = g.contours([0, 0, 0, 1, 1, 1], [0.5])
  assert.deepEqual([...out.lines], [0, 1.5, 1, 2.5, 2, 3.5])
})

test('typed input views respect byte offsets and leave their backing buffers alone', () => {
  const xy = Float64Array.of(99, ...mesh.x, ...mesh.y, 99)
  const faces = Uint16Array.of(99, ...mesh.triangles.flat(), 99)
  const samples = Float32Array.of(99, ...field, ...levels, 99)
  const masks = Uint8Array.of(1, 0, 1, 0)
  const inputs = [xy, faces, samples, masks]
  const before = structuredClone(inputs)
  const engine = Engine.triangulation({
    x: xy.subarray(1, 5), y: xy.subarray(5, 9),
    triangles: faces.subarray(1, 7), mask: masks.subarray(1, 3),
  })
  const expected = Engine.triangulation({ ...mesh, mask: [false, true] }).contours(field, levels)
  assert.deepEqual(engine.contours(samples.subarray(1, 5), samples.subarray(5, 7)), expected)
  assert.deepEqual(inputs, before)
})

test('triangle rows and packed indices preserve the supplied diagonal', () => {
  const triangles = Uint32Array.from(mesh.triangles.flat())
  const packed = Engine.triangulation({ ...mesh, triangles })
  triangles.fill(0)
  const out = packed.contours(field, levels)
  assert.deepEqual(out, Engine.triangulation(mesh).contours(field, levels))
  assert.deepEqual([...out.lines], [0.75, 1.25, 0.75, 0.5, 0.5, 0, 2.25, 1.75, 2.25, 1.5, 1.5, 0])
  assert.deepEqual([...out.paths], [0, 3, 6])
  assert.deepEqual([...out.rings], [0, 7])
  assert.deepEqual(out.fills.slice(0, 2), out.fills.slice(-2))
})

test('masks exclude the specified faces and are copied on setup', () => {
  const mask = Uint8Array.of(0, 2)
  const engine = Engine.triangulation({ ...mesh, mask })
  mask.fill(0)
  const masked = engine.contours(field, [0.5])
  assert.deepEqual([...masked.lines], [1.5, 1, 1, 0])
  assert.deepEqual(masked, Engine.triangulation({ ...mesh, mask: [false, true] }).contours(field, [0.5]))
  const empty = Engine.triangulation({ ...mesh, triangles: [] }).contours(field, levels)
  assert.deepEqual([...empty.levels], [0, 0, 0])
  assert.deepEqual([...empty.bands], [0, 0])
})

test('a missing grid corner leaves a triangle just like an explicit mesh', () => {
  const grid = Engine.grid(axes)
  const explicit = Engine.triangulation({
    x: [0, 1, 0, 1], y: [0, 0, 1, 1], triangles: [[0, 1, 2], [1, 3, 2]],
  })
  const z = [0, 1, 0, NaN]
  const out = grid.contours(z, levels)
  assert.deepEqual([...out.lines], [0.25, 0.75, 0.25, 0, 0.75, 0.25, 0.75, 0])
  assert.deepEqual(out, explicit.contours(z, levels))
})

test('missing samples create a hole and changing validity rebuilds the topology', () => {
  const axis = [0, 1, 2, 3, 4]
  const grid = Engine.grid({ x: axis, y: axis })
  const z = new Float64Array(25).fill(0.5)
  const solid = grid.contours(z, levels)
  z[12] = NaN
  const hole = grid.contours(z, levels)
  assert.deepEqual([...solid.polygons], [0, 1])
  assert.deepEqual([...hole.polygons], [0, 2])
  assert.deepEqual([...hole.bands], [0, 1])
  z[12] = 0.5
  assert.deepEqual(grid.contours(z, levels), solid)
})

test('results survive memory growth and callers can mutate their own copies', () => {
  const grid = Engine.grid(axes)
  const first = grid.contours(field, levels)
  const expected = structuredClone(first)
  const many = Float64Array.from({ length: 16384 }, (_, i) => (i + 0.5)/16384)
  const second = grid.contours(field, many, 'lines')
  assert.equal(second.lines.length, 4*many.length)
  assert.deepEqual(first, expected)
  for (const array of Object.values(first)) array.fill(99)
  assert.deepEqual(grid.contours(field, levels), expected)
})

test('all seven buffers can be transferred together without detaching the engine', () => {
  const engine = Engine.triangulation(mesh)
  const original = engine.contours(field, levels)
  const transfer = Object.values(original).map(array => array.buffer)
  const received = structuredClone(original, { transfer })
  assert(transfer.every(buffer => buffer.detached))
  assert.deepEqual(engine.contours(field, levels), received)
})

test('limits are inclusive, independent per instance and recoverable', () => {
  const grid = Engine.grid(axes)
  const other = Engine.grid(axes)
  grid.setLimits({ maxLevels: 1 })
  assert.throws(() => grid.contours(field, levels), error(-11))
  grid.setLimits({ maxEdges: 0 })
  assert.throws(() => grid.contours(field, levels), error(-10))
  grid.setLimits({ maxVertices: 8 })
  assert.throws(() => grid.contours(field, levels), error(-9))
  const out = other.contours(field, levels)
  grid.setLimits({ maxVertices: 9, maxEdges: 4, maxLevels: 2 })
  assert.deepEqual(grid.contours(field, levels), out)
  grid.setLimits()
  assert.equal(grid.contours(field, [0.2, 0.5, 0.8]).paths.length, 4)
})

test('malformed JS inputs cannot silently wrap or truncate to valid values', () => {
  const grid = Engine.grid(axes)
  for (const bad of [-1, 1.5, 2**32, NaN, Infinity]) {
    assert.throws(() => grid.setLimits({ maxVertices: bad }), RangeError)
    assert.throws(() => Engine.grid({ ...axes, nx: bad }), RangeError)
    assert.throws(() => Engine.triangulation({ ...mesh, triangles: [bad, 1, 2] }), error(-2))
  }
  for (const triangles of [[0, 1], [[0, 1]], [[0, 1, 2, 3]]]) {
    assert.throws(() => Engine.triangulation({ ...mesh, triangles }), error(-8))
  }
  assert.throws(() => Engine.triangulation({ ...mesh, mask: [true] }), error(-8))
  assert.throws(() => Engine.triangulation({ ...mesh, mask: [false, 256] }), TypeError)
  assert.throws(() => Engine.triangulation({ ...mesh, triangles: [[0, 1, 2], undefined] }), error(-8))
  assert.throws(() => Engine.triangulation({ ...mesh, triangles: [0, 1, undefined] }), error(-2))
  assert.throws(() => Engine.triangulation({ ...mesh, mask: [false, undefined] }), TypeError)
  assert.throws(() => grid.contours([0, 1, '2', 3], levels), TypeError)
  assert.throws(() => grid.contours(field, levels, 'unknown'), error(-7))
  assert.throws(() => grid.contours([1], levels), error(-8))
  assert.throws(() => Engine.grid({ ...axes, nx: 3 }), error(-8))
})

test('impossible shapes and masked indices are rejected before any extraction', () => {
  assert.throws(() => Engine.grid({ ...axes, nx: 1 }), error(-8))
  assert.throws(() => Engine.grid({ ...axes, ny: 0 }), error(-8))
  assert.throws(() => Engine.grid({ ...axes, nx: 2**16, ny: 2**16 }), RangeError)
  assert.throws(() => Engine.triangulation({ ...mesh, y: [0, 1] }), error(-8))
  for (const bad of [-1, 1.5, mesh.x.length, 2**32]) {
    const triangles = [[0, 1, 3], [0, bad, 2]]
    assert.throws(() => Engine.triangulation({ ...mesh, triangles, mask: [false, true] }), {
      name: 'ContourError', code: -2, message: /Vertex index/,
    })
  }
})

test('the level limit is checked before reading the requested thresholds', () => {
  const grid = Engine.grid(axes)
  const thresholds = { length: 1, get 0() { return assert.fail('unexpected read') } }
  grid.setLimits({ maxLevels: 0 })
  assert.throws(() => grid.contours(field, thresholds), error(-11))
  grid.setLimits()
  assert.deepEqual([...grid.contours(field, [0.5]).paths], [0, 2])
})

test('unknown contour errors preserve the code in the fallback message', () => {
  const unknown = new ContourError(-999)
  assert.equal(unknown.code, -999)
  assert.equal(unknown.message, 'Contour kernel error -999')
})

test('kernel errors retain their codes and bad levels do not poison the instance', () => {
  const g = Engine.grid(axes)
  for (const bad of [[], [0, 0], [1, 0], [NaN]]) {
    assert.throws(() => g.contours(field, bad), error(-7))
  }
  assert.throws(() => g.contours(field, [1], 'fills'), error(-7))
  assert.deepEqual([...g.contours(field, [0.5]).paths], [0, 2])
  const invalid = Engine.grid({ ...axes, x: [0, Infinity] })
  assert.throws(() => invalid.contours(field, levels), error(-1))
  const degenerate = Engine.triangulation({ ...mesh, triangles: [[0, 0, 1]] })
  assert.throws(() => degenerate.contours(field, levels), error(-3))
  const duplicate = Engine.triangulation({ ...mesh, triangles: [[0, 1, 3], [0, 1, 3]] })
  assert.throws(() => duplicate.contours(field, levels), error(-4))
})

test('an input getter cannot replace the current field mid-call', () => {
  const g = Engine.grid(axes)
  const values = { length: 4, get 0() { return g.contours(field, levels) } }
  assert.throws(() => g.contours(values, levels), /already running/)
  assert.equal(g.contours(field, levels).lines.length, 8)
})

test('a shrinking typed array cannot leave samples from a previous field', () => {
  const grid = Engine.grid(axes)
  const expected = grid.contours(field, levels)
  const z = new Float64Array(new ArrayBuffer(32, { maxByteLength: 32 }))
  const thresholds = {
    length: 1,
    get 0() {
      z.buffer.resize(16)
      return 0.5
    },
  }
  assert.throws(() => grid.contours(z, thresholds), error(-8))
  assert.deepEqual(grid.contours(field, levels), expected)
})

test('typed scalar storage must fill the whole field despite shadowed length metadata', () => {
  const grid = Engine.grid(axes)
  grid.contours(field, levels)
  for (const Type of [Float32Array, Float64Array]) {
    for (const values of [[], [1, 0], [1, 0, 1, 0, 1]]) {
      assert.throws(() => grid.contours(withLength(Type.from(values), 4), levels), error(-8))
    }
  }
  const replacement = Float64Array.of(1, 0, 1, 0)
  const expected = Engine.grid(axes).contours(replacement, levels)
  assert.deepEqual(grid.contours(replacement, levels), expected)
})

test('typed threshold storage must replace every threshold despite shadowed length metadata', () => {
  const grid = Engine.grid(axes)
  grid.contours(field, levels)
  for (const Type of [Float32Array, Float64Array]) {
    for (const values of [[], [0.4], [0.2, 0.5, 0.8]]) {
      assert.throws(() => grid.contours(field, withLength(Type.from(values), 2)), error(-8))
    }
  }
  const replacement = Float64Array.of(0.2, 0.8)
  const expected = Engine.grid(axes).contours(field, replacement)
  assert.deepEqual(grid.contours(field, replacement), expected)
})

test('typed scalar replacement uses the storage length after reading thresholds', () => {
  const grid = Engine.grid(axes)
  grid.contours(field, [0.5])
  const replacement = Float64Array.of(1, 0, 1, 0)
  const thresholds = {
    length: 1,
    get 0() {
      withLength(replacement, 0)
      return 0.5
    },
  }
  const expected = Engine.grid(axes).contours([1, 0, 1, 0], [0.5])
  assert.deepEqual(grid.contours(replacement, thresholds), expected)
})

test('typed threshold replacement ignores later public length changes', () => {
  const grid = Engine.grid(axes)
  grid.contours(field, levels)
  const replacement = Float64Array.of(0.2, 0.8)
  let reads = 0
  Object.defineProperty(replacement, 'length', { get: () => reads++ === 0 ? 2 : 1 })
  const expected = Engine.grid(axes).contours(field, [0.2, 0.8])
  assert.deepEqual(grid.contours(field, replacement), expected)
})
