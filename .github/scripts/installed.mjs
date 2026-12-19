import assert from 'node:assert/strict'
import { createRequire } from 'node:module'
import * as wasm from 'litetok'
import * as node from 'litetok/node'

const require = createRequire(import.meta.url)
const binary = require.resolve('litetok-' + process.argv[2])
assert(binary.endsWith('.node'))
assert.equal(require.cache[binary]?.exports.Tokenizer, node.Tokenizer)
const text = 'Hello, world!'
const count = new wasm.Tokenizer('llama3').countEstimate(text)
assert(count > 0)
assert.equal(new node.Tokenizer('llama3').countEstimate(text), count)
