import assert from 'node:assert/strict'
import { test } from 'node:test'
import { Engine } from '@bokeh/contour'

const square = { x: [0, 1], y: [0, 1] }
const split = { x: [0, 1, 0, 1], y: [0, 0, 1, 1], triangles: [[0, 1, 3], [0, 3, 2]] }

test('a supplied diagonal overrides the grid saddle decision', () => {
  const z = [1, 0, 0, 1]
  const levels = [-Infinity, 0, 0.5, 1, Infinity]
  const grid = Engine.grid(square).contours(z, levels)
  const mesh = Engine.triangulation(split).contours(z, levels)
  // Both have two paths at 0.5. Only the mesh connects the two high corners.
  assert.deepEqual([...grid.levels], [0, 0, 0, 2, 2, 2])
  assert.deepEqual(grid.levels, mesh.levels)
  assert.deepEqual([...grid.lines], [0.5, 0, 0, 0.5, 0.5, 1, 1, 0.5])
  assert.deepEqual([...mesh.lines], [0.5, 0, 1, 0.5, 0.5, 1, 0, 0.5])
  assert.deepEqual([...grid.bands], [0, 0, 1, 3, 3])
  assert.deepEqual([...mesh.bands], [0, 0, 2, 3, 3])
})

test('a bore keeps its clockwise hole and interrupts a crossing isoline', () => {
  // The same square annulus as explicit_mesh_with_a_bore_keeps_an_interior_ring in Rust.
  const x = [0, 4, 4, 0, 1, 3, 3, 1]
  const mesh = Engine.triangulation({
    x, y: [0, 0, 4, 4, 1, 1, 3, 3],
    triangles: [
      [0, 1, 5], [0, 5, 4], [1, 2, 6], [1, 6, 5],
      [2, 3, 7], [2, 7, 6], [3, 0, 4], [3, 4, 7],
    ],
  })
  const { fills, rings, polygons, bands } = mesh.contours(new Float64Array(8).fill(1), [0, 1, 2])
  assert.deepEqual([...bands], [0, 1, 1]) // Equality belongs to the lower band.
  assert.deepEqual([...polygons], [0, 2])
  assert.deepEqual([...rings], [0, 5, 10])
  const areas = [0, 1].map(r => {
    const xy = fills.subarray(2*rings[r], 2*rings[r + 1])
    assert.deepEqual(xy.slice(0, 2), xy.slice(-2))
    let area = 0
    for (let i = 2; i < xy.length; i += 2) area += xy[i-2]*xy[i+1] - xy[i-1]*xy[i]
    return area/2
  })
  assert.deepEqual(areas, [16, -4])

  const { lines, paths } = mesh.contours(x, [2])
  assert.deepEqual([...paths], [0, 3, 6])
  const spans = [0, 1].map(p => {
    const xy = lines.subarray(2*paths[p], 2*paths[p + 1])
    return [xy[1], xy.at(-1)]
  })
  assert.deepEqual(spans.toSorted((a, b) => a[0] - b[0]), [[1, 0], [4, 3]])
})

for (const [name, make] of [
  ['grid', () => Engine.grid(square)],
  ['triangulation', () => Engine.triangulation(split)],
]) {
  test(`reusing a ${name} across missing samples and layer changes matches fresh extractions`, () => {
    const values = [-1, 0, 1, NaN]
    const empty = new Float64Array()
    const zero = Uint32Array.of(0)
    const engine = make()
    // All 256 corner patterns, including plateaus and changing active cells.
    for (let pattern = 0; pattern < 256; pattern++) {
      const z = Float64Array.from([0, 1, 2, 3], i => values[(pattern >> (2*i)) & 3])
      const levels = pattern % 2 ? [-Infinity, 0, Infinity] : [-1, -0.5, 0, 0.5, 1]
      const expected = make().contours(z, levels)
      assert.deepEqual(engine.contours(z, levels, 'lines'), {
        ...expected, fills: empty, rings: zero, polygons: zero, bands: zero,
      }, `lines for ${z}`)
      assert.deepEqual(engine.contours(z, levels, 'fills'), {
        ...expected, lines: empty, paths: zero, levels: zero,
      }, `fills for ${z}`)
      assert.deepEqual(engine.contours(z, levels), expected, `both layers for ${z}`)
    }
  })
}
