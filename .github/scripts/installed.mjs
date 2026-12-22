import assert from 'node:assert/strict'
import { createRequire } from 'node:module'

// Pass package names as arguments so Deno can run without environment access.
const [packageName, nativePackage] = process.argv.slice(2)
assert(packageName)
const main = await import(packageName)
const wasm = await import(packageName + '/wasm')
assert.equal(main.TextTokenizer, wasm.TextTokenizer)

function estimates(sdk) {
  const text = 'Hello, 세계!'
  const count = new sdk.TextTokenizer('llama3').countEstimate(text)
  const chat = sdk.estimateChatCompletions({ model: 'gpt-4o', messages: [{ role: 'user', content: text }] })
  assert(count > 0 && chat.total > 0)
  return { count, chat }
}

const expected = estimates(wasm)
assert.deepEqual(estimates(main), expected)
if (nativePackage) {
  const node = await import(packageName + '/node')
  const require = createRequire(import.meta.url)
  const binary = require.resolve(nativePackage)
  assert(binary.endsWith('.node'))
  assert.equal(require.cache[binary]?.exports.TextTokenizer, node.TextTokenizer)
  assert.deepEqual(estimates(node), expected)
}
