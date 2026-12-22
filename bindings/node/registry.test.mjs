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
  if (request.url.startsWith('/v1/')) return response.end(json)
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

for (const [target, { Estimator, estimateSingleUser }] of Object.entries({ wasm, native })) {
  const expected = estimateSingleUser(base, 'Hi')
  const mythos = 'claude-mythos-5'

  test(`${target}: fetched models override built-in ones, and custom models override both`, async () => {
    const url = `${origin}/v1`
    const fetched = await Estimator.fetch({ url })
    assert(fetched instanceof Estimator)
    assert.equal(requested.at(-1), '/v1/latest.json')
    assert.equal(fetched.registryVersion, 7)
    assert.equal(fetched.registryError, null)
    assert.equal(fetched.estimateSingleUser(mythos, 'Hi'), expected + 100)
    assert.equal(fetched.estimateSingleUser('claude-next', 'Hi'), expected + 200)
    for (const id of ['new-base', 'new-field', 'camel-case', 'too-large']) {
      assert.throws(() => fetched.estimateSingleUser(id, 'Hi'), { code: 'InvalidArg' })
    }
    const body = { model: base, messages: [{ role: 'user', content: 'Hi' }] }
    assert.equal(fetched.estimateMessages(body).calibrated, true)

    const models = [
      { id: mythos, base, framing: { reply: 7 } },
      { id: 'mine', base: 'claude-next', framing: { perMessage: 3 } },
    ]
    const custom = await Estimator.fetch({ url, models, version: 7 })
    assert.equal(requested.at(-1), '/v1/7.json')
    assert.equal(custom.estimateSingleUser(mythos, 'Hi'), expected + 1)
    assert.equal(custom.estimateSingleUser('mine', 'Hi'), expected + 201)
  })

  test(`${target}: a failed download leaves the built-in data in use`, async () => {
    for (const [path, reason] of [
      ['error', /status 500/],
      ['html', /^invalid registry: /],
      ['slow', /timeout/],
    ]) {
      const estimator = await Estimator.fetch({ url: `${origin}/${path}`, timeoutMs: 500 })
      assert.equal(estimator.registryVersion, null)
      assert.match(estimator.registryError, reason)
      assert.equal(estimator.estimateSingleUser(base, 'Hi'), expected)
    }
  })

  test(`${target}: a pinned version is never replaced by other data`, async () => {
    await assert.rejects(Estimator.fetch({ url: `${origin}/v1`, version: 6 }), /another version/)
    await assert.rejects(Estimator.fetch({ url: `${origin}/error`, version: 7 }), /status 500/)
    await assert.rejects(Estimator.fetch({ version: 0 }), { code: 'InvalidArg' })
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
}
