import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import * as wasm from 'stopdividingbyfour'
import * as native from 'stopdividingbyfour/node'

const snapshot = process.env.PUBLISHED_REGISTRY ?? new URL('../../apps/registry/public/v1/latest.json', import.meta.url)
const registry = wasm.Registry.fromJson(readFileSync(snapshot, 'utf8'))
const offline = new wasm.Estimator()
const failed = await wasm.Estimator.fetch({ fetch: async () => new Response(null, { status: 503 }) })
const fetched = new wasm.Estimator({ registry })
const targets = [wasm, offline, failed, fetched]
const codestral = ['codestral-2508', 'codestral-latest', 'mistral-code-fim-latest', 'mistral-code-latest']
const mistral = [
  'magistral-medium-latest',
  'magistral-small-latest',
  'mistral-5-0-flash',
  'mistral-5-0-nano',
  'mistral-5-flash',
  'mistral-5-nano',
  'mistral-large-4',
  'mistral-large-4-0',
  'mistral-large-latest',
  'mistral-medium',
  'mistral-medium-2604',
  'mistral-medium-3',
  'mistral-medium-3-5',
  'mistral-medium-3.5',
  'mistral-medium-latest',
  'mistral-small-2603',
  'mistral-small-latest',
  'mistral-vibe-cli-fast',
  'mistral-vibe-cli-latest',
  'mistral-vibe-cli-with-tools',
]
const single = [{ role: 'user', content: 'Hi' }]
const alternating = ['user', 'assistant', 'user'].map((role) => ({ role, content: 'x' }))

test('WASM uses the resolved Mistral framing for single and alternating turns', () => {
  assert.equal(failed.registryVersion, null)
  assert.match(failed.registryError, /503/)
  for (const model of [...mistral, ...codestral]) {
    for (const messages of [single, alternating]) {
      const input = messages === single ? 'Hi' : messages
      const expected = native.estimateChatCompletions({ model, messages })
      for (const api of targets) {
        assert.deepEqual(api.estimateChatCompletions({ model, messages }), expected, model)
        assert.deepEqual(api.estimateResponses({ model, input }), expected, model)
      }
    }
  }
})

test('Codestral substitution only applies to requests', () => {
  for (const model of codestral) {
    for (const api of [offline, failed, fetched]) {
      assert.equal(api.estimateResponses({ model, input: 'Hi' }).total, 4)
      assert.throws(() => api.countEstimate(model, 'Hi'), { code: 'InvalidArg' })
    }
  }
})

test('WASM renders flat and nested Mistral functions as a single array', () => {
  const model = 'mistral-large-4'
  const city = { name: 'city', parameters: { type: 'object' } }
  for (const functions of [[city], [city, { name: 'country' }]]) {
    const tools = functions.map((fn) => ({ type: 'function', ...fn }))
    const nested = functions.map((fn) => ({ type: 'function', function: fn }))
    const expected = native.estimateResponses({ model, input: 'Hi', tools })
    for (const api of targets) {
      assert.deepEqual(api.estimateResponses({ model, input: 'Hi', tools }), expected)
      assert.deepEqual(api.estimateChatCompletions({ model, messages: single, tools: nested }), expected)
    }
  }
})

test('lone surrogates in tool property names count as U+FFFD', () => {
  const body = (key) => ({
    model: 'gpt-4o',
    input: 'Hi',
    tools: [
      { type: 'function', name: 'city', parameters: { type: 'object', properties: { [key]: { type: 'string' } } } },
    ],
  })
  const expected = native.estimateResponses(body('\ufffd'))
  for (const api of [native, ...targets]) {
    for (const key of ['\ud800', '\udfff']) assert.deepEqual(api.estimateResponses(body(key)), expected)
  }
})

test('WASM reads the exact UTF-8 request length when reusing a large input buffer', () => {
  for (const input of ['a'.repeat(1_500_000), '語'.repeat(1024), 'Hi']) {
    const body = { model: 'gpt-4o', input }
    const expected = native.estimateResponses(body)
    for (const api of targets) assert.deepEqual(api.estimateResponses(body), expected)
  }
})

test('WASM caps the total and overhead independently at the JS binding limit', () => {
  const limit = 0x7fffffff
  const messages = Array(32_768).fill({ role: 'user', content: 'hi' })
  const body = { model: 'large', messages }
  const base = 'claude-sonnet-5-5'
  const perMessage = 65_535
  const { text } = native.estimateMessages({ model: base, messages })
  const remaining = limit - perMessage * messages.length
  // Move each of the total and overhead one token below and above the cap.
  for (const reply of [remaining - text - 1, remaining - text + 1, remaining - 1, remaining + 1]) {
    const models = [{ id: body.model, base, framing: { perMessage, reply } }]
    const expected = new native.Estimator({ models }).estimateMessages(body)
    const overhead = perMessage * messages.length + reply
    assert.equal(expected.total, Math.min(limit, overhead + text))
    assert.equal(expected.overhead, Math.min(limit, overhead))
    for (const api of [new wasm.Estimator({ models }), new wasm.Estimator({ models, registry })]) {
      assert.deepEqual(api.estimateMessages(body), expected)
    }
  }
})
