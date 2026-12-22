import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import * as wasm from 'stopdividingbyfour'
import * as native from 'stopdividingbyfour/node'

// CI also runs a copy of this file outside the repository, against the installed packages.
const file =
  process.env.REQUEST_CASES ?? new URL('../../crates/stopdividingbyfour-providers/tests/requests.json', import.meta.url)
const cases = JSON.parse(readFileSync(file, 'utf8'))
const methods = {
  messages: 'estimateMessages',
  chat_completions: 'estimateChatCompletions',
  responses: 'estimateResponses',
}
const malformed = { code: 'InvalidArg', message: /^invalid request body: / }

assert.ok(cases.length > 0)
for (const [target, api] of Object.entries({ wasm, native })) {
  for (const { api: name, name: title, body, estimate, error } of cases) {
    test(`${target}, ${name}: ${title}`, () => {
      const run = () => api[methods[name]](body)
      if (estimate) {
        const total = estimate.text + estimate.image + estimate.audio + estimate.overhead
        assert.deepEqual(run(), { total, ...estimate })
      } else {
        assert.throws(run, error ? { code: 'InvalidArg', message: error } : malformed)
      }
    })
  }

  test(`${target}: bodies that are not objects, and lone surrogates`, () => {
    for (const body of [undefined, null, 'Hi']) {
      for (const method of Object.values(methods)) assert.throws(() => api[method](body), malformed)
    }
    const chat = (content, extra) => ({ model: 'gpt-4o', messages: [{ role: 'user', content }], ...extra })
    assert.deepEqual(
      api.estimateChatCompletions(chat('a\ud800b "\\ud800"', { tools: undefined })),
      api.estimateChatCompletions(chat('a\ufffdb "\\ud800"')),
    )
  })

  test(`${target}: one Claude message is the calibrated estimate`, () => {
    const model = 'claude-sonnet-5-5'
    const { total } = api.estimateMessages({ model, messages: [{ role: 'user', content: 'Hello, Claude' }] })
    assert.equal(total, api.estimateSingleUser(model, 'Hello, Claude'))
  })

  test(`${target}: Claude models that share a tokenizer share the text estimate, uncalibrated`, () => {
    const estimate = (model) => api.estimateMessages({ model, messages: [{ role: 'user', content: 'Hello, Claude' }] })
    const trained = 'claude-sonnet-5-5'
    assert.ok(api.requestModels().includes('claude-opus-5-5'))
    for (const model of api.requestModels()) {
      const { total, text, calibrated } = estimate(model)
      assert.equal(text, estimate(trained).text, model)
      assert.equal(total, api.estimateSingleUser(model, 'Hello, Claude'), model)
      assert.equal(calibrated, model === trained, model)
    }
  })
}
