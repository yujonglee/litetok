// The Rust property runner sends one case at a time so it can shrink failures.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { createInterface } from 'node:readline'
import * as wasm from 'stopdividingbyfour/wasm'
import * as native from 'stopdividingbyfour/node'

const methods = {
  messages: 'estimateMessages',
  chat_completions: 'estimateChatCompletions',
  responses: 'estimateResponses',
}

const snapshot = readFileSync(new URL('../../apps/registry/public/v1/latest.json', import.meta.url), 'utf8')

function replay({ sdk, estimator, custom }, input) {
  const { api, estimate, body } = input
  if (api === 'image') {
    const { model, width, height, detail, count } = input
    const bytes = Uint8Array.from(input.png)
    assert.deepEqual(sdk.imageDimensions(bytes), { width, height, format: 'png' })
    assert.equal(new sdk.Model(model).countImage(width, height, detail), count)
    assert.equal(sdk.ImageCounter.fromModel(model).countBytes(bytes, detail), count)
    return
  }
  if (api === 'media') {
    const { model, duration, audio, video, silent } = input
    assert.equal(sdk.AudioCounter.fromModel(model).count(duration), audio)
    assert.equal(new sdk.Model(model).countVideo(duration), video)
    assert.equal(sdk.VideoCounter.fromModel(model).count(duration, 'default', 1, false), silent)
    return
  }
  if (api === 'prefix') {
    const tokenizer = new sdk.TextTokenizer(input.name)
    const prefix = tokenizer.prefix()
    prefix.append(input.first)
    const fork = prefix.fork()
    fork.append(input.suffix)
    assert.equal(prefix.estimate(), input.before)
    assert.equal(fork.estimate(), input.count)
    assert.equal(tokenizer.countEstimate(input.first + input.suffix), input.count)
    return
  }
  if (api === 'text') {
    assert.deepEqual(sdk.estimateText(input.model, input.text), estimate)
    assert.deepEqual(sdk.estimateText(input.model, Buffer.from(input.text)), estimate)
    if (input.model === 'gpt-4o') assert.equal(custom.countEstimate(input.model, input.text), estimate.count)
    return
  }
  for (const target of [sdk, estimator, custom]) {
    const run = () => target[methods[api]](body)
    if (estimate) assert.deepEqual(run(), estimate)
    else assert.throws(run, { code: 'InvalidArg', message: input.malformed ? /^invalid request body: / : input.error })
  }
  if (estimate && api === 'messages' && body.model === 'claude-sonnet-5-5') {
    assert.deepEqual(custom.estimateMessages({ ...body, model: 'local' }), { ...estimate, calibrated: false })
  }
}

const targets = Object.entries({ native, wasm }).map(([name, sdk]) => {
  const registry = sdk.Registry.fromJson(snapshot)
  const custom = new sdk.Estimator({ registry, models: [{ id: 'local', base: 'claude-sonnet-5-5' }] })
  return { name, sdk, estimator: new sdk.Estimator(), custom }
})
for await (const line of createInterface({ input: process.stdin })) {
  const input = JSON.parse(line)
  let reply = 'ok'
  for (const target of targets) {
    try {
      replay(target, input)
    } catch (error) {
      reply = JSON.stringify({ name: target.name, registry: target.custom.registryVersion, error: error.stack })
      break
    }
  }
  console.log(reply)
}
