import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'

const read = (path: string) => readFileSync(path, 'utf8')
const python = read('bindings/python/stopdividingbyfour/__init__.py')
const stub = read('bindings/python/stopdividingbyfour/_stopdividingbyfour.pyi')
const typescript = read('bindings/node/index.d.ts')

function names(source: string, pattern: RegExp): string[] {
  return Array.from(source.matchAll(pattern), ([, name]) =>
    /^[A-Z]/.test(name!) ? name! : name!.replace(/[A-Z]/g, (letter) => '_' + letter.toLowerCase()),
  ).sort()
}

test('Python, JS/WASM and C expose the same top-level estimators as Rust', () => {
  const rust = /^pub fn (estimate_\w+)\(/gm
  const expected = [
    ...names(read('crates/stopdividingbyfour-runtime/src/estimate.rs'), rust),
    ...names(read('crates/stopdividingbyfour-providers/src/lib.rs'), rust),
  ].sort()
  assert.ok(expected.length > 0)
  assert.deepEqual(names(stub, /^def (estimate_\w+)\(/gm), expected)
  assert.deepEqual(names(typescript, /^export declare function (estimate[A-Z]\w+)\(/gm), expected)
  const header = read('crates/stopdividingbyfour-ffi/include/stopdividingbyfour.h')
  assert.deepEqual(names(header, /\bstopdividingbyfour_(estimate_\w+)\(/g), expected)
})

test('Python and TypeScript expose the same public names and members', () => {
  const declarations = python + '\n' + stub
  const py = names(declarations, /^(?:class |def |(?=\w+ = Literal\[))([a-zA-Z]\w*)/gm)
  const exported = python.match(/^__all__ = \[([^\]]+)\]/m)
  assert.ok(exported)
  assert.deepEqual(py, names(exported[1]!, /"(\w+)"/g))
  const ts = names(typescript, /^export (?:declare )?(?:function|class|interface|type|const) ([a-zA-Z]\w*)/gm)

  // Python names these inline TS unions and also exports the standalone token breakdown.
  const pythonOnly = new Set(['ImageDetail', 'ImageFormat', 'VideoResolution', 'TokenBreakdown'])
  // These option objects correspond to keyword arguments in Python.
  const tsOnly = new Set(['RegistryRequest', 'VideoMetadata'])
  assert.deepEqual(
    ts.filter((name) => !tsOnly.has(name)),
    py.filter((name) => !pythonOnly.has(name)),
  )

  const pyMembers = new Map<string, string[]>()
  for (const [, owner, body] of declarations.matchAll(/^class ([A-Za-z]\w*).*:\n((?: .*\n|\n)*)/gm)) {
    if (pythonOnly.has(owner!)) continue
    pyMembers.set(owner!, names(body!, /^    (?:def )?([a-zA-Z]\w*)[:(]/gm))
  }
  const tsMembers = new Map<string, string[]>()
  for (const [, owner, body] of typescript.matchAll(
    /^export (?:declare class|interface) ([A-Za-z]\w*) \{\n([\s\S]*?)^}/gm,
  )) {
    if (tsOnly.has(owner!)) continue
    const fields = names(body!, /^  (?:static |get )?([a-zA-Z]\w*)\??[:(]/gm)
    const shared = fields.filter((name) => {
      if (owner === 'TextTokenizer' && name === 'to_string') return false // JS string conversion
      if (owner === 'CustomModel' && name === 'id') return false // inherited from _CustomModelId
      return name !== 'constructor'
    })
    tsMembers.set(owner!, shared)
  }
  assert.deepEqual(tsMembers, pyMembers)
})

test('Python and TypeScript string literals match the Rust enums', () => {
  const enums = {
    ImageDetail: 'core/src/media.rs',
    ImageFormat: 'core/src/sniff.rs',
    VideoResolution: 'core/src/media.rs',
    TextFallback: 'runtime/src/estimate.rs',
    TokenizerFamily: 'registry/src/family.rs',
  }
  const unions = new Set<string>()
  for (const [name, path] of Object.entries(enums)) {
    const source = read(`crates/stopdividingbyfour-${path}`)
    const impl = source.split(`impl ${name} {`)[1]?.split('\n}')[0]
    const body = impl?.split('fn as_str(')[1]?.split('\n    }')[0]
    assert.ok(body, `${name}::as_str`)
    const values = Array.from(body.matchAll(/Self::\w+ => "(\w+)"/g), ([, value]) => value)
    assert.ok(values.length > 0, name)
    const literal = `Literal["${values.join('", "')}"]`
    unions.add(`'${values.join("' | '")}'`)
    assert.ok(python.includes(literal) || stub.includes(literal), `${name} needs ${literal}`)
  }
  assert.deepEqual(new Set(typescript.match(/'\w+'(?: \| '\w+')+/g)), unions)
})

test('Registry.fetch documentation includes the Rust offline rule', () => {
  const rule = read('crates/stopdividingbyfour-providers/src/offline.md').trim()
  assert.ok(rule)
  assert.ok(read('crates/stopdividingbyfour-pyo3/src/providers.rs').includes(rule))
  assert.ok(typescript.includes(rule))
})
