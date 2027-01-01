// Stage the compiled module with its source provenance and checksums.
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'

const read = (command, ...args) => execFileSync(command, args, { encoding: 'utf8' }).trim()
const sha256 = bytes => createHash('sha256').update(bytes).digest('hex')

export function checkSource(revision) {
  process.chdir(fileURLToPath(new URL('../', import.meta.url)))
  const current = read('git', 'rev-parse', 'HEAD')
  assert.equal(read('git', 'status', '--porcelain'), '', 'Build the bundle from a clean checkout')
  if (revision !== undefined) assert.equal(current, revision, 'Source revision changed during the build')
  return current
}

export async function stageBundle(expectedRevision) {
  const revision = checkSource(expectedRevision)
  const workspace = JSON.parse(read('cargo', 'metadata', '--locked', '--no-deps', '--format-version=1'))
  const kernel = workspace.packages.find(pkg => pkg.id === workspace.workspace_default_members[0])
  if (process.env.GITHUB_REF_TYPE === 'tag') {
    assert.equal(process.env.GITHUB_REF_NAME, 'v' + kernel.version, 'Tag must match the kernel version')
  }

  const target = 'wasm32-unknown-unknown'
  const wasm = readFileSync(`target/${target}/release/contour.wasm`)
  const { instance } = await WebAssembly.instantiate(wasm)
  const abi = instance.exports.abi_version()
  const spec = readFileSync('wasm/ABI.md', 'utf8')
  assert.equal(spec.split('\n')[0], '# Contour binary interface v' + abi)
  const metadata = {
    source: kernel.repository,
    revision,
    committed_at: read('git', 'show', '-s', '--format=%cI', 'HEAD'),
    crate: kernel.name,
    version: kernel.version,
    rust: read('rustc', '--version').split(' ')[1],
    target,
    abi,
    sha256: sha256(wasm),
  }

  mkdirSync('target/bundle', { recursive: true })
  const files = {
    'contour.wasm': wasm,
    'contour.wasm.json': JSON.stringify(metadata, null, 2) + '\n',
    'ABI.md': spec,
    'LICENSE.txt': readFileSync('LICENSE.txt'),
  }
  const checksums = []
  for (const [name, data] of Object.entries(files)) {
    writeFileSync('target/bundle/' + name, data)
    checksums.push(sha256(data) + '  ' + name)
  }
  writeFileSync('target/bundle/SHA256SUMS', checksums.join('\n') + '\n')
  checkSource(revision)
  console.log(`Staged ${kernel.name} ${kernel.version} (${revision}) in target/bundle/`)
  return metadata
}

if (import.meta.main) {
  const [, , arg, expected] = process.argv
  if (arg === '--check-source') console.log(checkSource(expected))
  else await stageBundle(arg)
}
