// Every entry in package.json exports exactly the values and class members its declarations list.

import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { registerHooks } from 'node:module'
import { test } from 'node:test'

import ts from 'typescript'

const read = (path) => readFileSync(new URL(path, import.meta.url), 'utf8')

// Workers import a `.wasm` file as a compiled module.
registerHooks({
  load(url, context, nextLoad) {
    if (!url.endsWith('.wasm')) return nextLoad(url, context)
    const source = `import { readFileSync } from 'node:fs'
      export default new WebAssembly.Module(readFileSync(new URL(${JSON.stringify(url)})))`
    return { format: 'module', source, shortCircuit: true }
  },
})

function declaredMember(owner, member) {
  const isStatic = ts.getCombinedModifierFlags(member) & ts.ModifierFlags.Static
  const path = `${owner}.${isStatic ? '' : 'prototype.'}${member.name.getText()}`
  if (ts.isMethodDeclaration(member)) return `${path}()`
  if (ts.isGetAccessor(member)) return `get ${path}`
  if (ts.isSetAccessor(member)) return `set ${path}`
  throw new Error(`cannot check the declaration of ${path}`)
}

function declaredSurface(path) {
  const surface = new Set()
  for (const node of ts.createSourceFile(path, read(path), ts.ScriptTarget.Latest, true).statements) {
    if (ts.isInterfaceDeclaration(node) || ts.isTypeAliasDeclaration(node)) continue
    if (!ts.isClassDeclaration(node) && !ts.isFunctionDeclaration(node)) {
      throw new Error(`cannot check this declaration: ${node.getText()}`)
    }
    const name = node.name.text
    surface.add(name)
    for (const member of node.members ?? []) {
      if (!ts.isConstructorDeclaration(member)) surface.add(declaredMember(name, member))
    }
  }
  return [...surface].sort()
}

// Properties every function or prototype has.
const builtin = new Set(['length', 'name', 'prototype', 'arguments', 'caller'])

function members(path, object, ignored) {
  return Object.entries(Object.getOwnPropertyDescriptors(object)).flatMap(([name, { get, set, value }]) => {
    if (ignored.has(name)) return []
    const at = `${path}.${name}`
    if (get || set) return [...(get ? [`get ${at}`] : []), ...(set ? [`set ${at}`] : [])]
    return typeof value === 'function' ? `${at}()` : `${at}: ${typeof value}`
  })
}

function runtimeSurface(module) {
  return Object.entries(module)
    .flatMap(([name, value]) => {
      if (typeof value !== 'function') return `${name}: ${typeof value}`
      const prototype = value.prototype ? members(`${name}.prototype`, value.prototype, new Set(['constructor'])) : []
      return [name, ...members(name, value, builtin), ...prototype]
    })
    .sort()
}

for (const [entry, { types, ...files }] of Object.entries(JSON.parse(read('package.json')).exports)) {
  for (const [condition, file] of Object.entries(files)) {
    test(`${entry} (${condition}) matches ${types}`, async () => {
      assert.deepEqual(runtimeSurface(await import(file)), declaredSurface(types))
    })
  }
}
