// Exercise the release inputs locally. This entry point never uploads anything.
import { execFileSync } from 'node:child_process'
import { copyFileSync, mkdirSync, mkdtempSync } from 'node:fs'
import { resolve } from 'node:path'
import { checkSource, stageBundle } from './bundle.mjs'

const revision = checkSource()
mkdirSync('target', { recursive: true })
const dist = mkdtempSync(resolve('target', 'rehearsal-'))
const run = (command, ...args) => execFileSync(command, args, {
  stdio: 'inherit', env: { ...process.env, CONTOUR_DIST_DIR: dist, CONTOUR_CHECK_TYPES: '1' },
})

run('uvx', 'pytest@9.2.0', '-q', 'tools')
run('python3', 'tools/dev.py', 'check')
run('cargo', 'package', '--locked', '-p', 'bokeh-contour')
run('npm', 'test', '--prefix', 'typescript')
run('sh', 'tools/test-python.sh', '3.14', '--parity')
run('npm', 'run', 'build', '--prefix', 'site')
const { version } = await stageBundle(revision)
const crate = 'bokeh-contour-' + version + '.crate'
copyFileSync('target/package/' + crate, dist + '/' + crate)
run('python3', 'tools/distributions.py', dist, '--local', '--wasm', 'target/bundle/contour.wasm')
checkSource(revision)
console.log('Local rehearsal passed. Host distributions and checksums:', dist)
