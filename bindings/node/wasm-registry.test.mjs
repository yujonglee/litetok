import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import * as wasm from 'stopdividingbyfour'

// Limit each Wasm memory to 8 MiB so a real allocation failure is cheap and deterministic.
const limit = '--wasm-max-mem-pages=128'
if (process.execArgv.includes(limit)) {
  const held = process.argv[2] === 'held'
  const file = new URL('../../crates/stopdividingbyfour-providers/tests/registry.json', import.meta.url)
  const models = [{ id: 'mine', base: 'claude-next' }]
  const api = held ? new wasm.Estimator({ registry: wasm.Registry.fromJson(readFileSync(file, 'utf8')), models }) : wasm
  const body = (content) => ({ model: held ? 'mine' : 'claude-sonnet-5-5', messages: [{ role: 'user', content }] })
  const expected = api.estimateMessages(body('Hi'))
  models[0].id = 'changed'

  // The smaller input fits, but parsing it exceeds the limit. The larger one traps in input().
  const large = body('x'.repeat((held ? 9 : 6) << 20))
  assert.throws(() => api.estimateMessages(large), WebAssembly.RuntimeError)
  assert.deepEqual(api.estimateMessages(body('Hi')), expected)
  if (held) assert.equal(api.registryVersion, 7)
} else {
  for (const target of ['shared', 'held']) {
    test(`WASM: ${target} estimator recovers after a trap`, () => {
      execFileSync(process.execPath, [limit, import.meta.filename, target])
    })
  }

  test('WASM: validation reuses the instance, excessive request growth releases it', (t) => {
    const instances = t.mock.method(WebAssembly, 'Instance')
    const estimator = new wasm.Estimator()
    const expected = estimator.countEstimate('gpt-4o', 'Hi')
    assert.throws(() => estimator.estimateMessages({}), { code: 'InvalidArg' })
    assert.equal(estimator.countEstimate('gpt-4o', 'Hi'), expected)
    assert.equal(instances.mock.callCount(), 1)

    assert.ok(estimator.countEstimate('gpt-4o', new Uint8Array(17 << 20)) > 0)
    assert.equal(instances.mock.callCount(), 1)
    assert.equal(estimator.countEstimate('gpt-4o', 'Hi'), expected)
    assert.equal(instances.mock.callCount(), 2)
  })
}
