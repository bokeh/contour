import { parse } from 'parse5'

export function inspectHtml(source) {
  const links = []
  const ids = new Set()
  const canonicals = []
  const markdown = []
  const indexes = []
  const examples = []
  const visit = node => {
    if (node.tagName) {
      const attrs = Object.fromEntries(node.attrs.map(({ name, value }) => [name, value]))
      if (attrs.id !== undefined) ids.add(attrs.id)
      const canonical = node.tagName === 'link' &&
        (attrs.rel ?? '').toLowerCase().split(/\s+/).includes('canonical')
      if (canonical && attrs.href !== undefined) canonicals.push(attrs.href)
      if (node.tagName === 'link') {
        if (attrs.rel === 'alternate' && attrs.type === 'text/markdown') markdown.push(attrs.href)
        if (attrs.rel === 'describedby' && attrs.type === 'text/plain') indexes.push(attrs.href)
      }
      // Expressive Code encodes line breaks in the copy button with DEL.
      if (node.tagName === 'button' && attrs['data-code'] !== undefined) {
        examples.push(attrs['data-code'].replaceAll('\x7f', '\n'))
      }
      for (const name of ['href', 'src']) {
        if (attrs[name] !== undefined && !(canonical && name === 'href')) links.push(attrs[name])
      }
    }
    for (const child of node.childNodes ?? []) visit(child)
  }
  visit(parse(source))
  return { links, ids, canonicals, markdown, indexes, examples }
}
