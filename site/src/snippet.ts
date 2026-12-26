import { source as repository } from '../guide.mjs'

export function exampleSource(file: string) {
  const language = { rs: 'rust', ts: 'typescript', py: 'python', mjs: 'wasm' }[file.split('.').pop()!]
  if (!language) throw Error('Unknown example file: ' + file)
  return repository + language + '/examples/' + file
}

// Keep displayed snippets tied to regions in executable examples.
export function snippet(source: string, name: string) {
  const prefix = source.includes('# example:') ? '# ' : '// '
  const marker = prefix + 'example:' + name + '\n'
  const start = source.indexOf(marker)
  const end = source.indexOf(prefix + 'end-example', start + marker.length)
  if (start < 0 || end < 0) throw Error('Missing executable example region: ' + name)
  const lines = source.slice(start + marker.length, end).trimEnd().split('\n')
  const indent = lines[0]?.match(/^ */)?.[0].length ?? 0
  return lines.map(line => line.slice(indent)).join('\n')
}
