import assert from 'node:assert/strict'
import { mkdirSync, readdirSync, readFileSync, unlinkSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { repository, site } from './guide.mjs'

const notes = fileURLToPath(new URL('../releases/', import.meta.url))
const pages = fileURLToPath(new URL('./src/content/docs/releases/', import.meta.url))
const versionFile = /^\d+\.\d+\.\d+\.md$/

export function versions(files = readdirSync(notes)) {
  return files.filter(name => name.endsWith('.md') && name !== 'unreleased.md').map(name => {
    assert(versionFile.test(name), 'Expected a versioned release note: ' + name)
    return name.slice(0, -3)
  }).toSorted((a, b) => b.localeCompare(a, 'en', { numeric: true }))
}

export function releasePage(version, markdown) {
  const title = 'Bokeh Contour ' + version
  const source = markdown.trim()
  const [heading, date, summary] = source.split(/(?:\r?\n){2,}/)
  assert.equal(heading, '# ' + title)
  const pending = date === 'Unreleased'
  const timestamp = Date.parse(date)
  const dated = Number.isFinite(timestamp) && new Date(timestamp).toISOString().slice(0, 10) === date
  assert(pending || dated, 'Expected Unreleased or a release date for ' + version)
  assert(summary && !summary.startsWith('#'), 'Missing release summary for ' + version)
  const links = ['[Release history](../)']
  if (!pending) links.push('[GitHub release and downloads](' + repository + '/releases/tag/v' + version + ')')
  const body = source.slice(heading.length).trim().replaceAll('](' + site, '](../../')
  return {
    entry: '## [' + version + '](./' + version + '/)\n\n' + date + '\n\n' + summary.replaceAll('](' + site, '](../'),
    page: ['---', 'title: ' + title, 'slug: releases/' + version, '---', '',
      body, '', links.join(' · '), ''].join('\n'),
  }
}

if (import.meta.main) {
  const history = ['---\ntitle: Release history\n---']
  const releases = versions()
  mkdirSync(pages, { recursive: true })
  // A branch switch can leave generated pages for versions no longer in the checkout.
  for (const file of readdirSync(pages)) {
    if (versionFile.test(file) && !releases.includes(file.slice(0, -3))) unlinkSync(join(pages, file))
  }
  for (const version of releases) {
    const file = version + '.md'
    const { entry, page } = releasePage(version, readFileSync(join(notes, file), 'utf8'))
    history.push(entry)
    writeFileSync(join(pages, file), page)
  }
  writeFileSync(join(pages, 'index.md'), history.join('\n\n') + '\n')
}
