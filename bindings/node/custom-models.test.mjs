import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import * as wasm from 'stopdividingbyfour'
import * as native from 'stopdividingbyfour/node'

// CI also runs a copy of this file outside the repository, against the installed packages.
const file =
  process.env.CUSTOM_MODEL_CASES ??
  new URL('../../crates/stopdividingbyfour-providers/tests/custom-models.json', import.meta.url)
const cases = JSON.parse(readFileSync(file, 'utf8'))
const snapshot = process.env.PUBLISHED_REGISTRY ?? new URL('../../apps/registry/public/v1/latest.json', import.meta.url)
const registry = wasm.Registry.fromJson(readFileSync(snapshot, 'utf8'))
const targets = {
  wasm: (models) => new wasm.Estimator({ models }),
  native: (models) => new native.Estimator({ models }),
  'wasm with registry': (models) => new wasm.Estimator({ registry, models }),
}
const methods = {
  messages: 'estimateMessages',
  chat_completions: 'estimateChatCompletions',
  responses: 'estimateResponses',
}

// The shared cases spell fields in snake case.
function camelCase(value) {
  if (Array.isArray(value)) return value.map(camelCase)
  if (typeof value !== 'object' || value === null) return value
  const camel = (key) => key.replace(/_[a-z]/g, ([, letter]) => letter.toUpperCase())
  return Object.fromEntries(Object.entries(value).map(([key, entry]) => [camel(key), camelCase(entry)]))
}

const base = 'claude-sonnet-5-5'

assert.ok(cases.length > 0)
for (const [target, createEstimator] of Object.entries(targets)) {
  for (const { name, models, api: endpoint, body, estimate, error } of cases) {
    test(`${target}: ${name}`, () => {
      const run = () => createEstimator(camelCase(models))[methods[endpoint]](body)
      if (estimate) {
        const total = estimate.text + estimate.image + estimate.audio + estimate.overhead
        assert.deepEqual(run(), { total, ...estimate })
      } else {
        assert.throws(run, { code: 'InvalidArg', message: error })
      }
    })
  }
}

for (const [target, api] of Object.entries({ wasm, native })) {
  test(`${target}: countEstimate respects custom models and reports the requested ID`, () => {
    const models = [
      { id: 'claude-next', base },
      { id: 'gpt-4o', base },
    ]
    const estimator = new api.Estimator({ models })
    for (const id of ['gpt-4o', 'claude-next', base]) {
      assert.throws(() => estimator.countEstimate(id, 'hello world'), {
        code: 'InvalidArg',
        message: `model "${id}" does not support text token counting`,
      })
    }
    assert.equal(new api.Estimator().countEstimate('gpt-4o', 'hello world'), 3)
  })

  test(`${target}: custom estimators still count strings and byte slices for built-in text models`, () => {
    const estimator = new api.Estimator({ models: [{ id: 'mine', base }] })
    const tokenizer = api.TextTokenizer.fromModel('gpt-4o')
    for (const text of ['é안녕', 'a\ud800b', '語'.repeat(30000), 'a'.repeat(1500000)]) {
      const bytes = new TextEncoder().encode(text)
      const expected = tokenizer.countEstimate(bytes)
      assert.equal(estimator.countEstimate('gpt-4o', text), expected)
      const slice = bytes.subarray(1)
      assert.equal(estimator.countEstimate('gpt-4o', slice), tokenizer.countEstimate(slice))
    }
  })

  test(`${target}: single user messages use the custom framing`, () => {
    const estimator = new api.Estimator({ models: [{ id: 'claude-next', base, framing: { reply: 106 } }] })
    const message = (model, content) => ({ model, messages: [{ role: 'user', content }] })
    for (const text of ['Hi', 'a'.repeat(1000), '안녕 🐾']) {
      const expected = api.estimateMessages(message(base, text)).total
      assert.equal(estimator.estimateMessages(message('claude-next', text)).total, expected + 100)
      assert.equal(estimator.estimateMessages(message(base, text)).total, expected)
    }
    const fallback = estimator.estimateMessages(message('claude-other', 'Hi'))
    assert.deepEqual(fallback, api.estimateMessages(message('claude-next', 'Hi')))
    assert.equal(fallback.calibrated, false)
    assert(fallback.text > 0)
  })

  test(`${target}: custom models stay in their estimator`, () => {
    const id = 'claude-mythos-5'
    const body = { model: id, messages: [{ role: 'user', content: 'Hi' }] }
    const before = api.estimateMessages(body)
    const model = { id, framing: { reply: 100 } }
    const estimator = new api.Estimator({ models: [model] })
    const corrected = estimator.estimateMessages(body)
    assert.notDeepEqual(corrected, before)
    model.framing.reply = 200
    assert.deepEqual(estimator.estimateMessages(body), corrected)
    assert.deepEqual(api.estimateMessages(body), before)
    assert.deepEqual(new api.Estimator().estimateMessages(body), before)
    assert.deepEqual(new api.Estimator({}).estimateMessages(body), before)
  })

  test(`${target}: options are checked`, () => {
    const message = 'invalid custom models: options.model is not a known field'
    assert.throws(() => new api.Estimator({ model: [] }), { code: 'InvalidArg', message })
    for (const options of [null, [], 'claude-next']) {
      assert.throws(() => new api.Estimator(options), { code: 'InvalidArg' })
    }
    for (const reply of [NaN, Infinity]) {
      const models = [{ id: 'claude-next', base, framing: { reply } }]
      assert.throws(() => new api.Estimator({ models }), { code: 'InvalidArg' })
    }
  })
}
