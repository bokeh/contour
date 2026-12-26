import { spawnSync } from 'node:child_process'
import { globSync } from 'node:fs'

export const site = new URL('https://contour.bokeh.org/')
export const repository = 'https://github.com/bokeh/contour'

// An older release tag may describe different examples. Only use an exact
// match, falling back to main for source archives without Git metadata.
function git(...args) {
  const result = spawnSync('git', args, { encoding: 'utf8' })
  return result.status === 0 ? result.stdout.trim() : undefined
}

export const revision = git('describe', '--tags', '--exact-match', '--match', 'v[0-9]*', 'HEAD') ??
  git('rev-parse', 'HEAD') ?? 'main'
export const source = repository + '/blob/' + revision + '/'

export function guidePages() {
  const pages = new Map()
  for (const file of globSync('dist/**/index.html', { exclude: ['dist/api/**'] })) {
    const url = new URL(file.slice('dist/'.length, -'index.html'.length), site)
    pages.set(url.href, file)
  }
  return pages
}

export const sidebar = [
  { label: 'Overview', link: '/' },
  'quickstart',
  { label: 'Using the library', items: ['rust', 'typescript', 'python', 'webassembly'] },
  { label: 'Concepts', items: ['meshes', 'saddle', 'geometry'] },
  { label: 'Howtos', items: [
    'recipes/reuse', 'recipes/logarithmic', 'recipes/triangles', 'recipes/missing', 'recipes/holes',
  ] },
  { label: 'Demos', items: ['typescript-demo', 'webassembly-demo', 'gallery'] },
  { label: 'Reference', items: [
    { label: 'Rust API', link: '/api/contour/' },
    'typescript-api',
    'python-api',
    'abi',
  ] },
  { label: 'Releases', items: ['releases'] },
]
