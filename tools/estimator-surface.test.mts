import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'

// The individual binding checks verify their own declarations against their implementations.
// Compare top-level estimators across those declarations, excluding instance methods.
function estimators(path: string, pattern: RegExp): string[] {
  const source = readFileSync(path, 'utf8')
  return Array.from(source.matchAll(pattern), ([, name]) =>
    name!.replace(/[A-Z]/g, (letter) => '_' + letter.toLowerCase()),
  ).sort()
}

test('Python, JS/WASM and C expose the same top-level estimators as Rust', () => {
  const rust = /^pub fn (estimate_\w+)\(/gm
  const expected = [
    ...estimators('crates/stopdividingbyfour-runtime/src/estimate.rs', rust),
    ...estimators('crates/stopdividingbyfour-providers/src/lib.rs', rust),
  ].sort()
  assert.ok(expected.length > 0)
  assert.deepEqual(
    estimators('bindings/python/stopdividingbyfour/_stopdividingbyfour.pyi', /^def (estimate_\w+)\(/gm),
    expected,
  )
  assert.deepEqual(estimators('bindings/node/index.d.ts', /^export declare function (estimate[A-Z]\w+)\(/gm), expected)
  assert.deepEqual(
    estimators('crates/stopdividingbyfour-ffi/include/stopdividingbyfour.h', /\bstopdividingbyfour_(estimate_\w+)\(/g),
    expected,
  )
})
