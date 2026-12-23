import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { createServer } from 'node:http'
import { after, before, test } from 'node:test'
import * as wasm from 'stopdividingbyfour'
import * as native from 'stopdividingbyfour/node'

// CI also runs a copy of this file outside the repository, against the installed packages.
const file =
  process.env.REGISTRY_FILE ?? new URL('../../crates/stopdividingbyfour-providers/tests/registry.json', import.meta.url)
const json = readFileSync(file, 'utf8')
const base = 'claude-sonnet-5-5'
const requested = []

const server = createServer((request, response) => {
  requested.push(request.url)
  if (request.url.startsWith('/slow/')) return
  if (request.url.startsWith('/html/')) return response.end('<html>')
  if (request.url === '/v1/latest.json') return response.end(json)
  response.writeHead(500).end()
})
let origin
before(async () => {
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve))
  origin = `http://127.0.0.1:${server.address().port}`
})
after(() => {
  server.closeAllConnections()
  server.close()
})

for (const [target, api] of Object.entries({ wasm, native })) {
  const { Estimator, Registry, estimateMessages } = api
  const hi = (model) => ({ model, messages: [{ role: 'user', content: 'Hi' }] })
  const expected = estimateMessages(hi(base)).total
  const mythos = 'claude-mythos-5'

  test(`${target}: registry sessions route Chat Completions and Responses bodies`, () => {
    const estimator = new Estimator({ registry: Registry.fromJson(json) })
    const chat = {
      model: base,
      tools: [{ type: 'function', function: { name: 'weather', description: 'Local weather' } }],
      messages: [
        { role: 'user', content: 'Hi' },
        { role: 'assistant', tool_calls: [{ type: 'function', function: { name: 'weather', arguments: '{}' } }] },
      ],
    }
    const responses = { model: base, input: 'Hello.', instructions: 'Be brief.' }
    assert.deepEqual(estimator.estimateChatCompletions(chat), api.estimateChatCompletions(chat))
    assert.deepEqual(estimator.estimateResponses(responses), api.estimateResponses(responses))
  })

  test(`${target}: fetched models override built-in ones, and custom models override both`, async () => {
    const url = `${origin}/v1`
    const fetched = await Estimator.fetch({ url })
    assert(fetched instanceof Estimator)
    assert.equal(requested.at(-1), '/v1/latest.json')
    assert.equal(fetched.registryVersion, 7)
    assert.equal(fetched.registryError, null)
    assert.equal(fetched.countEstimate('gpt-4', 'Hi'), new Estimator().countEstimate('gpt-4', 'Hi'))
    assert.equal(fetched.estimateMessages(hi(mythos)).total, expected + 100)
    assert.equal(fetched.estimateMessages(hi('claude-next')).total, expected + 200)
    for (const id of ['new-base', 'new-field', 'camel-case', 'too-large']) {
      assert.deepEqual(fetched.estimateMessages(hi(id)), api.estimateMessages(hi('unlisted')))
    }
    const body = { model: base, messages: [{ role: 'user', content: 'Hi' }] }
    assert.equal(fetched.estimateMessages(body).calibrated, true)

    const models = [
      { id: mythos, base, framing: { reply: 7 } },
      { id: 'mine', base: 'claude-next', framing: { perMessage: 3 } },
    ]
    const custom = await Estimator.fetch({ url, models })
    assert.equal(requested.at(-1), '/v1/latest.json')
    assert.equal(custom.estimateMessages(hi(mythos)).total, expected + 1)
    assert.equal(custom.estimateMessages(hi('mine')).total, expected + 201)
  })

  test(`${target}: immutable generations, trained framing and replacement coefficients`, async () => {
    const file = JSON.parse(json)
    const fetch = async () => new Response(JSON.stringify(file))
    const old = await Estimator.fetch({ fetch })
    const body = { model: base, messages: [{ role: 'user', content: 'Hello world' }] }
    const result = (estimator) => {
      const { total, calibrated } = estimator.estimateMessages(body)
      return [total, calibrated]
    }
    assert.deepEqual(result(old), [12, true])
    file.models[0].framing.reply = 16
    file.version++
    const text = 'Hello world'
    const before = old.countEstimate('gpt-4o', text)
    file.fits[1].bits[0] = 1120477417 // Increase the bias by 100.
    await assert.rejects(Registry.fetch({ fetch }), /invalid registry/)
    assert.equal((await Estimator.fetch({ fetch })).registryVersion, null)
    file.fits[1].coefficients_sha256 = '197c90a2f743e0ed02b738788e23a739de3cbf8b1e09eb8f9192d5e22e4fdaa6'
    const updated = await Estimator.fetch({ fetch })
    assert.equal(updated.registryVersion, 8)
    assert.deepEqual(result(updated), [22, false])
    assert.equal(updated.countEstimate('gpt-4o', text), before + 100)
    assert.equal(old.countEstimate('gpt-4o', text), before)
    assert.deepEqual(result(old), [12, true])
    file.fits[0].contract = 'linear-v2'
    assert.throws(() => Registry.fromJson(JSON.stringify(file)), /unsupported inference contract/)
  })

  test(`${target}: a failed download leaves the built-in data in use`, async () => {
    for (const [path, reason] of [
      ['error', /status 500/],
      ['html', /invalid registry: /],
      ['slow', /timeout/],
    ]) {
      const estimator = await Estimator.fetch({ url: `${origin}/${path}` })
      assert.equal(estimator.registryVersion, null)
      assert.match(estimator.registryError, reason)
      assert.equal(estimator.estimateMessages(hi(base)).total, expected)
    }
  })

  test(`${target}: invalid models are rejected`, async () => {
    const options = { url: `${origin}/v1`, models: [{ id: 'mine' }] }
    await assert.rejects(Estimator.fetch(options), { code: 'InvalidArg' })
  })

  test(`${target}: the constructor uses built-in data only`, () => {
    const estimator = new Estimator()
    assert.equal(estimator.registryVersion, null)
    assert.equal(estimator.registryError, null)
  })

  test(`${target}: a registry can be saved and used again without the network`, async () => {
    const { json: saved, version } = await Registry.fetch({ url: `${origin}/v1/` })
    assert.equal(requested.at(-1), '/v1/latest.json')
    assert.deepEqual([saved, version], [json, 7])
    const count = requested.length
    const models = [{ id: 'mine', base: 'claude-next' }]
    const estimator = new Estimator({ registry: Registry.fromJson(saved), models })
    assert.equal(estimator.registryVersion, 7)
    assert.equal(estimator.estimateMessages(hi('mine')).total, expected + 200)
    assert.equal(requested.length, count)
    for (const bad of ['<html>', '[]', '{"version":0,"models":[]}', undefined]) {
      assert.throws(() => Registry.fromJson(bad), { code: 'InvalidArg', message: /^invalid registry: / })
    }
    assert.throws(() => new Estimator({ registry: json }), { code: 'InvalidArg' })
  })

  test(`${target}: a given fetch is the only one used`, async () => {
    const urls = []
    const get = async (...args) => {
      urls.push(args)
      return new Response(json)
    }
    const url = 'https://models.internal/v1'
    assert.equal((await Registry.fetch({ url, fetch: get })).version, 7)
    assert.equal((await Estimator.fetch({ url, fetch: get })).registryVersion, 7)
    assert.deepEqual(urls, [[`${url}/latest.json`], [`${url}/latest.json`]])

    const cause = new Error('no route')
    const failing = { fetch: () => Promise.reject(cause) }
    await assert.rejects(Registry.fetch(failing), { message: 'cannot fetch the registry: no route', cause })
    assert.match((await Estimator.fetch(failing)).registryError, /no route/)
    for (const options of [{ fetch: 1 }, { url: 1 }, { timeoutMs: 1 }, { version: 7 }]) {
      await assert.rejects(Registry.fetch(options), { code: 'InvalidArg' })
      await assert.rejects(Estimator.fetch(options), { code: 'InvalidArg' })
    }
  })

  test(`${target}: variables change the URL and stop downloads`, async (t) => {
    t.after(() => {
      delete process.env.STOPDIVIDINGBYFOUR_REGISTRY_URL
      delete process.env.STOPDIVIDINGBYFOUR_OFFLINE
    })
    process.env.STOPDIVIDINGBYFOUR_REGISTRY_URL = `${origin}/v1`
    delete process.env.STOPDIVIDINGBYFOUR_OFFLINE
    assert.equal((await Registry.fetch()).version, 7)
    for (const value of ['', '0']) {
      process.env.STOPDIVIDINGBYFOUR_OFFLINE = value
      assert.equal((await Registry.fetch()).version, 7)
    }
    await assert.rejects(Registry.fetch({ url: `${origin}/error` }), /status 500/)

    const count = requested.length
    const get = () => assert.fail('fetched')
    for (const value of ['false', '1']) {
      process.env.STOPDIVIDINGBYFOUR_OFFLINE = value
      await assert.rejects(Registry.fetch({ fetch: get }), /STOPDIVIDINGBYFOUR_OFFLINE is set/)
    }
    const estimator = await Estimator.fetch()
    assert.match(estimator.registryError, /STOPDIVIDINGBYFOUR_OFFLINE is set/)
    assert.equal(estimator.estimateMessages(hi(base)).total, expected)
    assert.equal(requested.length, count)
  })
}
