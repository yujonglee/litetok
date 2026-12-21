import assert from 'node:assert/strict'
import { createRequire } from 'node:module'

const { PACKAGE_NAME, NATIVE_PACKAGE } = process.env
assert(PACKAGE_NAME && NATIVE_PACKAGE)
const wasm = await import(PACKAGE_NAME)
const node = await import(PACKAGE_NAME + '/node')
const require = createRequire(import.meta.url)
const binary = require.resolve(NATIVE_PACKAGE)
assert(binary.endsWith('.node'))
assert.equal(require.cache[binary]?.exports.Tokenizer, node.Tokenizer)
const text = 'Hello, world!'
const count = new wasm.Tokenizer('llama3').countEstimate(text)
assert(count > 0)
assert.equal(new node.Tokenizer('llama3').countEstimate(text), count)
