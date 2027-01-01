// Run the public tests outside the package so self-resolution
// cannot hide a missing declaration, entry point or embedded module.
import { execFileSync } from 'node:child_process'
import { strict as assert } from 'node:assert'
import { appendFileSync, cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { join, relative, resolve } from 'node:path'

const coverage = process.argv[2] === '--coverage'
assert(process.argv.length === 2 || (coverage && process.argv.length === 3), 'Usage: node check.mjs [--coverage]')
const coverageDir = resolve('../target/coverage/typescript')

mkdirSync('../work', { recursive: true })
const cwd = mkdtempSync(resolve('../work/ts-test-'))
const npm = process.env.npm_execpath
const run = (...args) => execFileSync(process.execPath, args, { cwd, stdio: 'inherit' })
try {
  const tarball = execFileSync(process.execPath, [
    npm, 'pack', '--ignore-scripts', '--silent', '--pack-destination', cwd,
  ], { encoding: 'utf8' }).trim()
  writeFileSync(join(cwd, 'package.json'), '{"type":"module","private":true}')
  run(npm, 'install', '--offline', '--ignore-scripts', '--no-audit', '--no-fund', './' + tarball)
  cpSync('tsconfig.strict.json', join(cwd, 'tsconfig.strict.json'))
  cpSync('test', join(cwd, 'test'), { recursive: true })
  run(resolve('node_modules/typescript/bin/tsc'), '--project', 'test')
  if (coverage) mkdirSync(coverageDir, { recursive: true })
  const coverageOptions = coverage ? [
    '--enable-source-maps', '--experimental-test-coverage',
    '--test-coverage-include=**/node_modules/@bokeh/contour/dist/index.js',
    '--test-coverage-include=**/node_modules/@bokeh/contour/src/index.ts',
    '--test-reporter=spec', '--test-reporter-destination=stdout',
    '--test-reporter=lcov', '--test-reporter-destination=' + join(coverageDir, 'lcov.info'),
  ] : []
  execFileSync(process.execPath, ['--test', ...coverageOptions, join(cwd, 'test/*.test.mjs')], { stdio: 'inherit' })
  if (coverage) {
    const source = relative(process.cwd(), join(cwd, 'node_modules/@bokeh/contour/src/index.ts'))
    const report = readFileSync(join(coverageDir, 'lcov.info'), 'utf8')
      .replaceAll('SF:' + source, 'SF:typescript/src/index.ts')
    assert.deepEqual(report.match(/^SF:.*$/gm), ['SF:typescript/src/index.ts'], 'Cover the installed API mapped to its TypeScript source')
    writeFileSync(join(coverageDir, 'lcov.info'), report)
    mkdirSync(join(coverageDir, 'typescript/src'), { recursive: true })
    cpSync('src/index.ts', join(coverageDir, 'typescript/src/index.ts'))
    cpSync('../LICENSE.txt', join(coverageDir, 'LICENSE.txt'))
    const counts = Object.fromEntries([...report.matchAll(/^(LF|LH|FNF|FNH|BRF|BRH):(\d+)$/gm)]
      .map(([, key, count]) => [key, Number(count)]))
    assert.equal(Object.keys(counts).length, 6, 'Include line, function and branch totals')
    const summary = [
      '### TypeScript API coverage', '', '| Metric | Covered | Total |', '| --- | ---: | ---: |',
      `| Lines | ${counts.LH} | ${counts.LF} |`,
      `| Functions | ${counts.FNH} | ${counts.FNF} |`,
      `| Branches | ${counts.BRH} | ${counts.BRF} |`, '',
    ].join('\n')
    writeFileSync(join(coverageDir, 'summary.md'), summary)
    if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, summary)
  }

  // Compile and execute the exact snippets readers copy, using the installed tarball.
  const snippets = [...readFileSync('README.md', 'utf8').matchAll(/```ts\r?\n([\s\S]*?)```/g)]
    .map((match) => match[1])
  assert.equal(snippets.length, 3, 'Check every README TypeScript example')
  const examples = [
    ['grid', snippets[0], `
if (String(first.lines) !== '0.5,1,0.5,0') throw new Error('README first grid result')
if (String(next.lines) !== '0,0.5,1,0.5') throw new Error('README updated grid result')
`],
    ['triangles', snippets[1] + '\n' + snippets[2], `
if (String(result.paths) !== '0,3,6') throw new Error('README triangle paths')
if (String(result.rings) !== '0,7') throw new Error('README triangle rings')
if (levels[1]! - levels[0]! !== 1) throw new Error('README first threshold paths')
`],
    ['quickstart', readFileSync('examples/quickstart.ts', 'utf8')],
    ['recipes', readFileSync('examples/recipes.ts', 'utf8')],
    ['islands', readFileSync('examples/islands.ts', 'utf8'), `
for (const [water, expected] of [[-8, 1], [0, 2], [10, 3], [0, 2]] as const) {
  const {count, shoreline, bandPaths} = islandMap(water)
  if (count !== expected || shoreline.split('M').length - 1 !== expected) throw Error('Unexpected shoreline at ' + water)
  if (bandPaths.length !== 12 || !bandPaths.some(d => d.length)) throw Error('Missing elevation bands')
}
`],
  ]
  mkdirSync(join(cwd, 'readme'))
  for (const [name, source, checks = ''] of examples) {
    writeFileSync(join(cwd, 'readme', name + '.ts'), source + checks)
  }
  writeFileSync(join(cwd, 'readme', 'tsconfig.json'), JSON.stringify({
    extends: '../tsconfig.strict.json',
    compilerOptions: {
      target: 'ES2022', lib: ['ES2022', 'DOM'], module: 'NodeNext',
      types: [], outDir: '../readme-js',
    },
  }))
  run(resolve('node_modules/typescript/bin/tsc'), '--project', 'readme')
  for (const [name] of examples) run(join(cwd, 'readme-js', name + '.js'))
  // Retain exactly the archive exercised by the installed-package tests.
  if (process.env.CONTOUR_DIST_DIR) {
    cpSync(join(cwd, tarball), join(process.env.CONTOUR_DIST_DIR, tarball))
  }
} finally {
  rmSync(cwd, { recursive: true, force: true })
}
