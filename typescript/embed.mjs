import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { copyFileSync, readFileSync, writeFileSync } from 'node:fs'

const manifest = JSON.parse(readFileSync('package.json', 'utf8'))
const workspace = JSON.parse(execFileSync('cargo', ['metadata', '--locked', '--no-deps', '--format-version=1']))
const kernel = workspace.packages.find(pkg => pkg.id === workspace.workspace_default_members[0])
assert.equal(manifest.version, kernel.version, 'Update the package version to match the Rust crate')
assert.equal(manifest.license, kernel.license)

const wasm = readFileSync('../target/wasm32-unknown-unknown/release/contour.wasm')
const { instance } = await WebAssembly.instantiate(wasm)
assert.equal(instance.exports.abi_version(), 1, 'Incompatible contour kernel ABI')
copyFileSync('../LICENSE.txt', 'dist/LICENSE.txt')

// Embed one module in the ESM dependency graph so an offline bundle needs no asset loader.
writeFileSync('dist/kernel.js', `export default "${wasm.toString('base64')}"\n`)
