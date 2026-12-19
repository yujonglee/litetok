import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { test } from 'node:test'

function affected(file) {
  return JSON.parse(execFileSync('npx', ['nx', 'show', 'projects', '--affected', '--files=' + file, '--json']))
}

test('a Python binding edit only affects Python', () => {
  assert.deepEqual(affected('bindings/python/src/lib.rs'), ['litetok-python'])
})

test('the npm package consumes the WASM build', () => {
  assert(affected('bindings/wasm/src/lib.rs').includes('litetok-node'))
})

test('the docs and both bindings consume registry data', () => {
  const projects = affected('crates/litetok-registry/tokenizers/llama3/generated/model.toml')
  for (const name of ['litetok-docs', 'litetok-python', 'litetok-node']) assert(projects.includes(name), name)
})

test('a shared dependency change reaches both bindings', () => {
  const projects = affected('Cargo.lock')
  assert(projects.includes('litetok-node'))
  assert(projects.includes('litetok-python'))
})
