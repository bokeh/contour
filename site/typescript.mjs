import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import ts from 'typescript'

// Generate declarations without requiring a separate build of the npm package.
const source = readFileSync('../typescript/src/index.ts', 'utf8')
const { outputText, diagnostics } = ts.transpileDeclaration(source, {
  fileName: 'index.ts',
  compilerOptions: { target: ts.ScriptTarget.ES2022, newLine: ts.NewLineKind.LineFeed, removeComments: true },
  reportDiagnostics: true,
})
assert.deepEqual(diagnostics, [], 'Cannot generate the TypeScript API declarations')

const file = ts.createSourceFile('index.d.ts', outputText, ts.ScriptTarget.ES2022)
export const declarations = new Map()

function add(name, node) {
  assert(!declarations.has(name), 'Duplicate TypeScript declaration: ' + name)
  declarations.set(name, node.getText(file).replace(/;$/gm, '').replace(/^    /gm, '  '))
}

for (const node of file.statements) {
  if (!node.modifiers?.some(m => m.kind === ts.SyntaxKind.ExportKeyword)) continue
  if (ts.isClassDeclaration(node) && node.name.text === 'Engine') {
    // Document the factories and instance methods separately from the private constructor.
    for (const member of node.members) {
      if (ts.isMethodDeclaration(member) && ts.isIdentifier(member.name) &&
          !(ts.getCombinedModifierFlags(member) & ts.ModifierFlags.NonPublicAccessibilityModifier)) {
        add('Engine.' + member.name.text, member)
      }
    }
  } else {
    add(node.name.text, node)
  }
}

export function signature(...names) {
  return names.map(name => {
    assert(declarations.has(name), 'Unknown TypeScript declaration: ' + name)
    return declarations.get(name)
  }).join('\n\n')
}
