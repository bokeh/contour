// Render the guide after Astro has expanded the executable examples and MDX
// components. Ignore the surrounding navigation and browser controls.
import assert from 'node:assert/strict'
import { posix } from 'node:path'
import { parse } from 'parse5'

const attr = (node, name) => node.attrs?.find(a => a.name === name)?.value
const hasClass = (node, name) => attr(node, 'class')?.split(/\s+/).includes(name)
const children = node => node.childNodes ?? []
const text = node => node.nodeName === '#text' ? node.value : children(node).map(text).join('')
const tag = name => node => node.tagName === name

function findAll(node, matches) {
  return matches(node) ? [node] : children(node).flatMap(child => findAll(child, matches))
}

function codeBlock(node) {
  const lines = findAll(node, child => hasClass(child, 'ec-line'))
  const code = lines.length ? lines.map(line => text(line).replace(/^\n$/, '')).join('\n') : text(node)
  return '```' + (attr(node, 'data-language') ?? '') + '\n' + code + '\n```'
}

function table(node, inline) {
  const rows = findAll(node, tag('tr')).map(row => children(row)
    .filter(cell => cell.tagName === 'th' || cell.tagName === 'td')
    .map(cell => inline(cell).trim().replaceAll('|', '\\|')))
  rows.splice(1, 0, rows[0].map(() => '---'))
  return rows.map(row => '| ' + row.join(' | ') + ' |').join('\n')
}

export function renderGuide(html, url, pages) {
  const document = parse(html)
  const [body] = findAll(document, node => hasClass(node, 'sl-markdown-content'))
  const [heading] = findAll(document, tag('h1'))
  assert(body && heading, 'Missing Starlight guide content at ' + url)
  const title = text(heading).trim()
  const tabs = new Map(findAll(body, node => attr(node, 'role') === 'tab')
    .map(tab => [attr(tab, 'id'), text(tab).trim()]))

  function link(href) {
    const target = new URL(href, url)
    // Keep interactive destinations and downloads on the live site.
    if (target.search || target.pathname.endsWith('-demo/') || !pages.has(target.origin + target.pathname)) {
      return target.href
    }
    return posix.relative(new URL(url).pathname, target.pathname + 'index.md') + target.hash
  }

  const inline = node => children(node).map(render).join('')
  const blocks = node => children(node).map(child => render(child).trim()).filter(Boolean).join('\n\n')

  function render(node) {
    const name = node.tagName
    if (node.nodeName === '#text') return node.value.replace(/\s+/g, ' ')
    if (!name || ['script', 'style', 'link', 'button', 'iframe'].includes(name) ||
        attr(node, 'data-html-only') !== undefined || hasClass(node, 'sl-anchor-link') ||
        hasClass(node, 'sr-only') || attr(node, 'role') === 'tablist') return ''
    const label = attr(node, 'data-markdown-link')
    if (label) return '[' + label + '](' + url + '#' + attr(node, 'id') + ')'
    if (attr(node, 'role') === 'tabpanel') {
      const language = tabs.get(attr(node, 'aria-labelledby'))
      assert(language, 'Missing tab label at ' + url)
      return '**' + language + '**\n\n' + blocks(node)
    }
    if (name === 'pre') return codeBlock(node)
    if (name === 'code') return '`' + text(node) + '`'
    if (name === 'table') return table(node, inline)
    if (name === 'ol' || name === 'ul') {
      return children(node).filter(tag('li')).map((item, index) =>
        (name === 'ul' ? '- ' : index + 1 + '. ') + inline(item).trim()).join('\n')
    }
    if (name === 'figure' && hasClass(node.parentNode, 'fields')) {
      const [image] = findAll(node, tag('img'))
      const [caption] = findAll(node, tag('figcaption'))
      return inline(caption) + ' — ' + attr(image, 'alt')
    }
    if (name === 'img') return attr(node, 'alt') ?? ''
    if (name === 'svg') return attr(node, 'aria-label') ? attr(node, 'aria-label') + '.' : ''
    if (name === 'a') {
      const [caption] = findAll(node, tag('h3'))
      const value = caption ? text(caption) : inline(node).trim()
      return (caption ? '### ' : '') + '[' + value + '](' + link(attr(node, 'href')) + ')'
    }
    if (name === 'strong' || name === 'summary') return '**' + inline(node) + '**'
    if (name === 'em') return '*' + inline(node) + '*'
    if (/^h[2-6]$/.test(name)) return '#'.repeat(Number(name[1])) + ' ' + inline(node)
    if (['p', 'figcaption', 'span'].includes(name)) return inline(node)
    return blocks(node)
  }

  const markdown = '# ' + title + '\n\n[HTML version](' + url + ')\n\n' + blocks(body) + '\n'
  return { title, markdown }
}
