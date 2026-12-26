// Same phase order, layer rotation and timing boundary as the native benchmark.
import {readFileSync} from "node:fs"
import {strict as assert} from "node:assert"

const module = await WebAssembly.compile(readFileSync("target/wasm32-unknown-unknown/release/contour.wasm"))
const cases = readFileSync("target/data/cases.csv", "utf8").trim().split("\n").slice(1)
console.log("case,host,phase,flags,ms,line_points,fill_points")
for (const row of cases) {
  const [key, vertices, cells] = row.split(",")
  const read = (field) => readFileSync(`target/data/${key}-${field}.bin`)
  const {abi_version, memory, setup, levels, run} = new WebAssembly.Instance(module).exports
  assert.equal(abi_version(), 1)
  const x = read("x"), y = read("y")
  const grid = key.startsWith("grid-")
  const ptr = setup(vertices, grid ? x.length/8 : 0, grid ? 0 : cells, x.length/8, y.length/8)
  assert(ptr > 0)
  const [xp, yp, zp, tp] = new Uint32Array(memory.buffer, ptr, 5)
  const copy = (addr, bytes) => new Uint8Array(memory.buffer, addr, bytes.length).set(bytes)
  copy(xp, x)
  copy(yp, y)
  if (!grid) copy(tp, read("triangles"))
  const lp = levels(9)
  new Float64Array(memory.buffer, lp, 9).set([20,30,40,50,60,70,80,90,100])
  for (let i = 1; i <= 16; i++) {
    const z = read(i*5)
    for (let j = 0; j < 3; j++) {
      const flags = (i+j)%3 + 1
      const start = performance.now()
      copy(zp, z)
      const address = run(flags)
      const elapsed = performance.now()-start
      assert(address > 0)
      const desc = new Uint32Array(memory.buffer, address, 14)
      if (i > 4) console.log([key, "node", i*5, flags, elapsed.toFixed(6), desc[1], desc[7]].join(","))
    }
  }
}
