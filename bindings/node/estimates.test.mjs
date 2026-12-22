import assert from 'node:assert/strict'
import { test } from 'node:test'
import * as wasm from 'stopdividingbyfour'
import * as native from 'stopdividingbyfour/node'

// Replay the same inputs against local builds and every installed platform package.
function* cases() {
  let seed = 42
  function random(limit) {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0
    return Math.floor((seed / 2 ** 32) * limit)
  }

  const pieces = ['a', 'Z', '7', ' ', '\n', '\0', '!', 'é', 'e\u0301', '한', '東京', '🐾', '\ud800', '\udfff']
  const widths = [0, 1, 7, 15, 16, 17, 23, 24, 25, 31, 32, 33, 63, 64, 65]
  for (const width of widths) {
    yield ['a'.repeat(width), new Uint8Array(width).fill(0xff)]
  }
  for (let i = 0; i < 512; i++) {
    let text = ''
    const runs = 1 + random(12)
    for (let j = 0; j < runs; j++) {
      text += pieces[random(pieces.length)].repeat(widths[random(widths.length)])
    }
    // Include views with a nonzero byteOffset, as returned by subarray and Buffer slices.
    const bytes = Uint8Array.from({ length: 2 + random(256) }, () => random(256))
    yield [text, bytes.subarray(1, -1)]
  }
}

test('generated estimates agree across WASM, native, strings, bytes and forked prefixes', () => {
  const encoder = new TextEncoder()
  assert.deepEqual(wasm.tokenizers(), native.tokenizers())
  assert.deepEqual(wasm.requestModels(), native.requestModels())
  const tokenizers = native.tokenizers().map((name) => [new native.TextTokenizer(name), new wasm.TextTokenizer(name)])
  const models = native.requestModels()
  assert.ok(tokenizers.length > 0 && models.length > 0)
  let index = 0
  for (const [text, suffix] of cases()) {
    const encoded = encoder.encode(text)
    // Only split after complete UTF-8 text. A sequence split across appends counts byte by byte.
    const combined = Buffer.concat([encoded, suffix])
    for (const pair of tokenizers) {
      const context = `case ${index}, ${pair[0].name}`
      const count = pair[0].countEstimate(encoded)
      const total = pair[0].countEstimate(combined)
      assert.ok(Number.isSafeInteger(count) && (text ? count > 0 : count === 0), context)
      assert.ok(Number.isSafeInteger(total) && (combined.length ? total > 0 : total === 0), context)
      for (const tokenizer of pair) {
        assert.equal(tokenizer.countEstimate(text), count, context)
        assert.equal(tokenizer.countEstimate(encoded), count, context)
        assert.equal(tokenizer.countEstimate(combined), total, context)
        const prefix = tokenizer.prefix()
        prefix.append(text)
        const fork = prefix.fork()
        fork.append(suffix)
        assert.equal(fork.estimate(), total, context)
        assert.equal(prefix.estimate(), count, context)
      }
    }
    for (const model of models) {
      const context = `case ${index}, ${model}`
      if (suffix.length) {
        const estimate = native.estimateSingleUser(model, suffix)
        assert.ok(Number.isSafeInteger(estimate) && estimate > 0, context)
        assert.equal(wasm.estimateSingleUser(model, suffix), estimate, context)
      }
      if (!text) continue
      const count = native.estimateSingleUser(model, encoded)
      assert.ok(Number.isSafeInteger(count) && count > 0, context)
      assert.equal(native.estimateSingleUser(model, text), count, context)
      assert.equal(wasm.estimateSingleUser(model, text), count, context)
      assert.equal(wasm.estimateSingleUser(model, encoded), count, context)
    }
    index++
  }
})
