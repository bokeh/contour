# @bokeh/contour

Compute isolines and filled bands in JavaScript or TypeScript. The ES module embeds the Rust WebAssembly kernel. It runs synchronously in modern browsers, workers and Node.js with no runtime dependencies or external asset requests.

<!-- package demos -->

| Thermal plate · Marching triangles | Wave interference · Marching squares |
| --- | --- |
| [![Temperature bands around a bore in a triangular mesh](https://contour.bokeh.org/screenshots/thermal-plate.webp)](https://contour.bokeh.org/webassembly-demo/?scene=plate) | [![Contour bands from two wave sources on a grid](https://contour.bokeh.org/screenshots/wave-interference.webp)](https://contour.bokeh.org/webassembly-demo/?scene=waves) |

<!-- end package demos -->

The declarations require TypeScript 5.7 or later. JavaScript callers do not need TypeScript. See the [TypeScript API reference](https://contour.bokeh.org/typescript-api/) for signatures, input shapes and return types.

## Install

```sh
npm install @bokeh/contour
```

The [npm package](https://www.npmjs.com/package/@bokeh/contour) includes the compiled kernel. Use an ES module import in a bundler or Node.js. No Rust toolchain or separate Wasm download is needed.

## Grid

On a unit square, a field rising from left to right has a vertical contour at 0.5. Change just the samples to make the contour horizontal.

```ts
import { Engine } from '@bokeh/contour'

const grid = Engine.grid({ x: [0, 1], y: [0, 1] })
const first = grid.contours([0, 1, 0, 1], [0.5])
const next = grid.contours([0, 0, 1, 1], [0.5])
console.log(first.lines) // [0.5, 1, 0.5, 0]
console.log(next.lines)  // [0, 0.5, 1, 0.5]
```

Grid samples are flat, in row-major order. The axes give the column and row counts. For a curvilinear grid, supply flattened coordinate matrices and specify `nx` (columns) for a full x matrix and `ny` (rows) for a full y matrix.

## Triangular mesh

Supply one x, y and scalar value per vertex. The engine follows your triangles, including the diagonal shared by the two faces here.

```ts
import { Engine } from '@bokeh/contour'

const mesh = Engine.triangulation({
  x: [0, 2, 0, 3],
  y: [0, 0, 1, 2],
  triangles: [[0, 1, 3], [0, 3, 2]],
})
const result = mesh.contours([0, 1, 0, 1], [0.25, 0.75])
console.log(result.paths) // [0, 3, 6] — two lines of three points each
console.log(result.rings) // [0, 7] — one closed ring
```

Triangle indices are zero-based. You can also pass a flat buffer such as `Uint32Array.of(0, 1, 3, 0, 3, 2)`. An optional `mask` has one boolean or byte per triangle. A true or nonzero entry excludes that face.

## Updating the field

Both constructors copy their inputs. Call `engine.contours(z, thresholds, layers)` again to reuse the mesh. Create another engine to change coordinates, connectivity or the face mask.

Coordinates must be finite. A nonfinite sample removes its incident triangles. A grid cell with one missing corner keeps the triangle formed by its three remaining corners, unless that remnant has zero area. Corner masking on concave cells can produce overlapping triangles. Use an explicit triangulation to control connectivity around such cutouts. The engine rebuilds topology when sample validity changes.

Thresholds must increase strictly. The outer thresholds can be infinite. Choose `'lines'`, `'fills'` or `'both'` (default). A single threshold produces lines only and is invalid with `'fills'`.

## Reading the geometry

Each call returns an independent `Output`. You can retain, modify or transfer the arrays without affecting the engine. The two coordinate buffers are interleaved `Float64Array` values in x, y order. The remaining buffers are `Uint32Array` offsets.

| Buffer | Each pair of consecutive offsets selects |
| --- | --- |
| `levels` | Paths for one threshold |
| `paths` | Points in `lines` for one path |
| `bands` | Polygons between two thresholds, excluding the lower value and including the upper |
| `polygons` | Rings for one polygon, exterior first and holes after it |
| `rings` | Points in `fills` for one closed ring |

Offsets start at zero and exclude the end. Equal offsets indicate an empty span. Multiply point offsets by two when slicing a coordinate buffer. For example, to visit every line at the first threshold of the mesh example, use this loop.

```ts
const { lines, paths, levels } = result
for (let p = levels[0]!; p < levels[1]!; p++) {
  const xy = lines.subarray(2 * paths[p]!, 2 * paths[p + 1]!)
  console.log(xy)
}
```

With `noUncheckedIndexedAccess`, the `!` tells TypeScript an offset exists. Each requested level has a pair of offsets, even when it has no paths. Each path in that range has two point offsets.

## Limits and errors

Use `engine.setLimits({ maxLevels: 100 })` to cap the number of thresholds for each call. Each setting replaces the previous limits. Omitted settings return to their defaults of 2,000,000 output vertices, 4,000,000 intermediate edges and 65,536 thresholds. Zero permits none. Call `engine.setLimits()` to restore all defaults.

Kernel failures throw `ContourError` with a numeric `code` matching the [WebAssembly error table](https://contour.bokeh.org/abi/#errors). The codes for vertex, edge and threshold limits are `-9`, `-10` and `-11`. You can retry a returned kernel error on the same engine. Allocation failure traps instead of returning a code. Discard the engine after any WebAssembly trap. Invalid JavaScript types and out-of-range unsigned arguments can also raise `TypeError` or `RangeError`.
