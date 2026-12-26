import { Engine } from '@bokeh/contour'

function reuse() {
  // example:reuse
  const grid = Engine.grid({ x: [0, 1], y: [0, 1] })
  const first = grid.contours([0, 1, 0, 1], [0.5], 'lines')
  const saved = first.lines
  const next = grid.contours([0, 0, 1, 1], [0.5], 'lines')
  console.log('Before:', saved, 'After:', next.lines)
  // end-example
  if (String(saved) !== '0.5,1,0.5,0') throw Error('Expected a retained vertical line')
  if (String(next.lines) !== '0,0.5,1,0.5') throw Error('Expected a horizontal line')
}

function logarithmic() {
  // example:logarithmic
  const axis = [1, 10, 100]
  const grid = Engine.grid({ x: axis, y: axis })
  const z = [0, 1, 2, 0, 1, 2, 0, 1, 2]
  const out = grid.contours(z, [0.5, 1.5], 'lines')
  console.log('Crossings:', out.lines)
  // end-example
  if (String(out.paths) !== '0,3,6' || String(out.lines) !== '5.5,100,5.5,10,5.5,1,55,100,55,10,55,1') {
    throw Error('Expected vertical lines at x = 5.5 and 55')
  }
}

function triangles() {
  // example:triangles
  const mesh = Engine.triangulation({
    x: [0, 2, 0, 3], y: [0, 0, 1, 2],
    triangles: [0, 1, 3, 0, 3, 2],
  })
  const out = mesh.contours([0, 1, 0, 1], [0.25, 0.75], 'both')
  for (let path = 0; path + 1 < out.paths.length; path++) {
    console.log('Line:', out.lines.subarray(2*out.paths[path]!, 2*out.paths[path + 1]!))
  }
  // end-example
  if (String(out.paths) !== '0,3,6') throw Error('Expected two three-point lines')
  if (String(out.rings) !== '0,7') throw Error('Expected one seven-point ring')
}

function missing() {
  // example:missing
  const grid = Engine.grid({ x: [0, 1], y: [0, 1] })
  const out = grid.contours([0, 1, 0, NaN], [0.5], 'lines')
  console.log('Clipped line:', out.lines)
  // end-example
  if (String(out.lines) !== '0.5,0.5,0.5,0') throw Error('Expected a clipped line')
}

function holes() {
  // example:holes
  const axis = [0, 1, 2, 3, 4]
  const grid = Engine.grid({ x: axis, y: axis })
  const samples = new Float64Array(25).fill(1)
  samples[12] = NaN
  const out = grid.contours(samples, [0, 2], 'fills')
  for (let polygon = 0; polygon + 1 < out.polygons.length; polygon++) {
    const first = out.polygons[polygon]!
    for (let ring = first; ring < out.polygons[polygon + 1]!; ring++) {
      const points = out.fills.subarray(2*out.rings[ring]!, 2*out.rings[ring + 1]!)
      console.log(ring === first ? 'exterior' : 'hole', points)
    }
  }
  // end-example
  if (String(out.bands) !== '0,1') throw Error('Expected one polygon')
  if (String(out.polygons) !== '0,2') throw Error('Expected an exterior and a hole')
  const hole = out.fills.subarray(2*out.rings[1]!, 2*out.rings[2]!)
  if (hole.length !== 10 || String(hole.subarray(0, 2)) !== String(hole.subarray(-2))) {
    throw Error('Expected a closed five-point hole')
  }
}

reuse()
logarithmic()
triangles()
missing()
holes()
