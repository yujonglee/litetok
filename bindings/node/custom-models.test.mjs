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
for (const [target, api] of Object.entries({ wasm, native })) {
  for (const { name, models, api: endpoint, body, estimate, error } of cases) {
    test(`${target}: ${name}`, () => {
      const run = () => new api.Estimator({ models: camelCase(models) })[methods[endpoint]](body)
      if (estimate) {
        const total = estimate.text + estimate.image + estimate.audio + estimate.overhead
        assert.deepEqual(run(), { total, ...estimate })
      } else {
        assert.throws(run, { code: 'InvalidArg', message: error })
      }
    })
  }

  test(`${target}: single user messages use the custom framing`, () => {
    const estimator = new api.Estimator({ models: [{ id: 'claude-next', base, framing: { reply: 106 } }] })
    for (const text of ['Hi', 'a'.repeat(1000), '안녕 🐾', new Uint8Array([72, 105])]) {
      const expected = api.estimateSingleUser(base, text)
      assert.equal(estimator.estimateSingleUser('claude-next', text), expected + 100)
      assert.equal(estimator.estimateSingleUser(base, text), expected)
    }
    const invalid = { code: 'InvalidArg' }
    for (const text of ['', new Uint8Array()]) {
      assert.throws(() => estimator.estimateSingleUser('claude-next', text), {
        ...invalid,
        message: 'expected a nonempty user message',
      })
    }
    assert.throws(() => estimator.estimateSingleUser('claude-other', 'Hi'), invalid)
    assert.throws(() => estimator.estimateSingleUser('claude-next', undefined))
    assert.throws(() => estimator.estimateSingleUser('claude-next', { length: 2 }))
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
