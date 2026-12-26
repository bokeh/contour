import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'

for (const [directory, names] of [
    ['target', ['abi_version', 'levels', 'memory', 'run', 'set_limits', 'setup']],
    ['target/no-abi', ['memory']],
]) {
    const module = new WebAssembly.Module(readFileSync(`${directory}/wasm32-unknown-unknown/release/contour.wasm`))
    assert.deepEqual(WebAssembly.Module.imports(module), [])
    assert.deepEqual(WebAssembly.Module.exports(module).map(item => item.name).toSorted(), names)
}
console.log('Checked standalone ABI exports and the Rust dependency opt-out')
