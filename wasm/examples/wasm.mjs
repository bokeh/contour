// Pass the bytes of contour.wasm.
// example:load
async function load(bytes) {
    const { instance } = await WebAssembly.instantiate(bytes)
    if (instance.exports.abi_version() !== 1) throw Error('Expected contour ABI v1')
    return instance.exports
}

function checked(address) {
    if (address <= 0) throw Error('Contour kernel error ' + address)
    return address
}
// end-example

export async function quickstartExample(bytes) {
    // example:setup
    const { memory, setup, levels, run } = await load(bytes)
    const mesh = checked(setup(4, 2, 0, 2, 2))
    const [x, y, z] = new Uint32Array(memory.buffer, mesh, 5)
    new Float64Array(memory.buffer, x, 2).set([0, 1])
    new Float64Array(memory.buffer, y, 2).set([0, 1])
    new Float64Array(memory.buffer, z, 4).set([0, 1, 0, 1])
    // end-example

    // example:line
    const threshold = checked(levels(1))
    new Float64Array(memory.buffer, threshold, 1)[0] = 0.5
    const lineResult = checked(run(1))
    const [points, count] = new Uint32Array(memory.buffer, lineResult, 2)
    const line = new Float64Array(memory.buffer, points, count*2).slice()
    console.log(line)
    // end-example

    // example:band
    const bounds = checked(levels(2))
    new Float64Array(memory.buffer, bounds, 2).set([0.25, 0.75])
    const bandResult = checked(run(2))
    const descriptor = new Uint32Array(memory.buffer, bandResult, 14)
    const [filledPoints, filledCount] = descriptor.subarray(6, 8)
    const band = new Float64Array(memory.buffer, filledPoints, filledCount*2).slice()
    console.log(band)
    // end-example
    return { line, band }
}

export async function gridExample(bytes) {
    const { memory, setup, levels, run } = await load(bytes)
    // Five byte addresses: x, y, samples, triangle indices and face mask.
    const mesh = checked(setup(4, 2, 0, 2, 2))
    const [x, y, z] = new Uint32Array(memory.buffer, mesh, 5)
    new Float64Array(memory.buffer, x, 2).set([0, 1])
    new Float64Array(memory.buffer, y, 2).set([0, 1])
    const threshold = checked(levels(1))
    new Float64Array(memory.buffer, threshold, 1)[0] = 0.5

    function line(samples) {
        new Float64Array(memory.buffer, z, 4).set(samples)
        const result = checked(run(1))
        const [points, count] = new Uint32Array(memory.buffer, result, 14)
        // Recreate views after run and copy points before the next call.
        return new Float64Array(memory.buffer, points, 2 * count).slice()
    }

    const first = line([0, 1, 0, 1]) // [0.5, 1, 0.5, 0]
    const next = line([0, 0, 1, 1])  // [0, 0.5, 1, 0.5]
    return { first, next }
}

export async function trianglesExample(bytes) {
    const { memory, setup, levels, run } = await load(bytes)
    // Grid width zero selects explicit triangles. Four vertices, two faces.
    const mesh = checked(setup(4, 0, 2, 4, 4))
    const [x, y, z, triangles] = new Uint32Array(memory.buffer, mesh, 5)
    new Float64Array(memory.buffer, x, 4).set([0, 2, 0, 3])
    new Float64Array(memory.buffer, y, 4).set([0, 0, 1, 2])
    new Float64Array(memory.buffer, z, 4).set([0, 1, 0, 1])
    new Uint32Array(memory.buffer, triangles, 6).set([0, 1, 3, 0, 3, 2])
    const threshold = checked(levels(2))
    new Float64Array(memory.buffer, threshold, 2).set([0.25, 0.75])
    const result = checked(run(3)) // Lines and filled bands.

    // The descriptor holds seven address/length pairs in this order.
    const descriptor = new Uint32Array(memory.buffer, result, 14)
    const names = ['lines', 'paths', 'levels', 'fills', 'rings', 'polygons', 'bands']
    return Object.fromEntries(names.map((name, i) => {
        const [address, count] = descriptor.subarray(2 * i, 2 * i + 2)
        const coordinates = name === 'lines' || name === 'fills'
        const ArrayType = coordinates ? Float64Array : Uint32Array
        const length = coordinates ? 2 * count : count
        return [name, new ArrayType(memory.buffer, address, length).slice()]
    }))
}
