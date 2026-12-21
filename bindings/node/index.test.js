import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'

import * as main from 'stopdividingbyfour'
import * as native from './native.js'
import * as node from 'stopdividingbyfour/node'
import * as wasm from 'stopdividingbyfour/wasm'

const invalid = { code: 'InvalidArg' }
const texts = [
  '',
  'Hello, world!',
  '123456789012AbcdefghijkLLL  \n。你好🐾한글Привет!!',
  'function foo(bar) { return bar + 1; }\n'.repeat(4000),
  // Too long to encode in place, so the string is encoded first.
  'The quick brown fox, 12345 times! こんにちは世界。\n'.repeat(40000),
]

for (const [entry, stopdividingbyfour] of Object.entries({ node, wasm })) {
  test(`${entry}: tokenizer`, () => {
    const tokenizer = new stopdividingbyfour.Tokenizer('o200k_base')
    assert.equal(tokenizer.name, 'o200k_base')
    assert.equal(tokenizer.family, 'bpe')
    assert.ok(tokenizer.countEstimate('Hello, world!') > 0)
    assert.equal(tokenizer.countEstimate(''), 0)
    assert.equal(String(tokenizer), 'Tokenizer("o200k_base")')
    assert.equal(stopdividingbyfour.Tokenizer.fromName('llama3').name, 'llama3')
    assert.ok(stopdividingbyfour.tokenizers().includes('o200k_base'))
  })

  test(`${entry}: prefix matches a full rescan`, () => {
    const tokenizer = new stopdividingbyfour.Tokenizer('llama3')
    const prefix = tokenizer.prefix()
    assert.equal(prefix.estimate(), 0)
    prefix.append('Hello, ')
    const fork = prefix.fork()
    prefix.append('world!')
    assert.equal(prefix.estimate(), tokenizer.countEstimate('Hello, world!'))
    assert.equal(fork.estimate(), tokenizer.countEstimate('Hello, '))
  })

  test(`${entry}: interleaved prefixes, forks, and large buffer growth`, () => {
    const tokenizer = new stopdividingbyfour.Tokenizer('o200k_base')
    const p1 = tokenizer.prefix()
    const p2 = tokenizer.prefix()
    const chunkA = 'alpha 🐾 '
    const chunkB = 'beta 日本語 '
    const largeChunk = 'const x = 12345; // grow linear memory\n'.repeat(5000)

    p1.append(chunkA)
    const f1 = p1.fork()
    p2.append(chunkB)
    // Forking an inactive prefix (p1 is inactive while p2 is active) and an active one (p2).
    const f1Inactive = p1.fork()
    const f2 = p2.fork()

    // Trigger scratch buffer / WASM linear memory growth while p2 is active.
    assert.equal(tokenizer.countEstimate(largeChunk), tokenizer.countEstimate(new TextEncoder().encode(largeChunk)))
    p1.append(largeChunk)
    p2.append('tail-2')
    f1.append('fork-1')
    f1Inactive.append('fork-1b')
    f2.append(largeChunk)

    assert.equal(p1.estimate(), tokenizer.countEstimate(chunkA + largeChunk))
    assert.equal(p2.estimate(), tokenizer.countEstimate(chunkB + 'tail-2'))
    assert.equal(f1.estimate(), tokenizer.countEstimate(chunkA + 'fork-1'))
    assert.equal(f1Inactive.estimate(), tokenizer.countEstimate(chunkA + 'fork-1b'))
    assert.equal(f2.estimate(), tokenizer.countEstimate(chunkB + largeChunk))
  })

  test(`${entry}: text as UTF-8 bytes`, () => {
    const tokenizer = new stopdividingbyfour.Tokenizer('o200k_base')
    const encoder = new TextEncoder()
    for (const text of texts) {
      const bytes = encoder.encode(text)
      assert.equal(tokenizer.countEstimate(bytes), tokenizer.countEstimate(text))
      const [a, b] = [tokenizer.prefix(), tokenizer.prefix()]
      a.append(bytes)
      b.append(text)
      assert.equal(a.estimate(), b.estimate())
    }
    const [model] = stopdividingbyfour.requestModels()
    assert.equal(
      stopdividingbyfour.estimateSingleUser(model, encoder.encode('Summarize this.')),
      stopdividingbyfour.estimateSingleUser(model, 'Summarize this.'),
    )
    // Invalid sequences are counted byte by byte.
    assert.ok(tokenizer.countEstimate(new Uint8Array([0xff, 0xfe, 0x41, 0xc3])) > 0)
    assert.throws(() => stopdividingbyfour.estimateSingleUser(model, new Uint8Array()), invalid)
  })

  test(`${entry}: single user message`, () => {
    const [model] = stopdividingbyfour.requestModels()
    assert.ok(stopdividingbyfour.estimateSingleUser(model, 'Summarize this paragraph.') > 0)
  })

  test(`${entry}: errors carry InvalidArg`, () => {
    assert.throws(() => new stopdividingbyfour.Tokenizer('nope'), invalid)
    assert.throws(() => stopdividingbyfour.estimateSingleUser('nope', 'x'), invalid)
    assert.throws(() => stopdividingbyfour.estimateSingleUser(stopdividingbyfour.requestModels()[0], ''), invalid)
  })
}

// A string handed to the addon is transcoded by Node, slowly and silently. With no string
// parameter for text, an entry that forgets to encode fails instead.
test('the addon takes text as bytes only', () => {
  const declarations = readFileSync(new URL('native.d.ts', import.meta.url), 'utf8')
  const strings = new Set([...declarations.matchAll(/(\w+): string\b/g)].map((match) => match[1]))
  assert.deepEqual([...strings].sort(), ['model', 'name'])
  assert.throws(() => native.estimateSingleUser(native.requestModels()[0], 'a string'))
})

test('node and native surfaces do not leak internal *_len or *_slice helpers', () => {
  const internalName = /(Len|Slice|_len|_slice)$/
  for (const [label, target] of [
    ['node exports', node],
    ['node Tokenizer', node.Tokenizer],
    ['node Tokenizer.prototype', node.Tokenizer.prototype],
    ['node PrefixEstimate', node.PrefixEstimate],
    ['node PrefixEstimate.prototype', node.PrefixEstimate.prototype],
    ['native exports', native],
    ['native Tokenizer', native.Tokenizer],
    ['native Tokenizer.prototype', native.Tokenizer.prototype],
    ['native PrefixEstimate', native.PrefixEstimate],
    ['native PrefixEstimate.prototype', native.PrefixEstimate.prototype],
  ]) {
    const leaked = Object.getOwnPropertyNames(target).filter((name) => internalName.test(name))
    assert.deepEqual(leaked, [], `${label} leaked internal helpers: ${leaked.join(', ')}`)
  }
})

test('the bare import is the wasm entry', () => {
  assert.equal(main.Tokenizer, wasm.Tokenizer)
})

test('wasm and node agree', () => {
  assert.deepEqual(wasm.tokenizers(), node.tokenizers())
  assert.deepEqual(wasm.requestModels(), node.requestModels())
  for (const name of node.tokenizers()) {
    const [a, b] = [new wasm.Tokenizer(name), new node.Tokenizer(name)]
    assert.equal(a.family, b.family)
    assert.equal(String(a), String(b))
    const [prefixA, prefixB] = [a.prefix(), b.prefix()]
    for (const text of texts) {
      assert.equal(a.countEstimate(text), b.countEstimate(text))
      prefixA.append(text)
      prefixB.append(text)
      assert.equal(prefixA.estimate(), prefixB.estimate())
      assert.equal(prefixA.fork().estimate(), prefixB.estimate())
    }
    const garbage = new Uint8Array([0xff, 0xfe, 0x41, 0xc3, 0xe3, 0x81])
    assert.equal(a.countEstimate(garbage), b.countEstimate(garbage))
  }
  for (const model of node.requestModels()) {
    for (const text of texts.slice(1)) {
      assert.equal(wasm.estimateSingleUser(model, text), node.estimateSingleUser(model, text))
    }
  }
  const message = (call) => {
    try {
      call()
    } catch (error) {
      return error.message
    }
  }
  // The wasm entry writes these messages in JavaScript, quoting the name as Rust does.
  for (const name of ['nope', '', 'o200k base', 'a"b\\c', 'tab\there\nand\r\0', '\x01\x7f\x9f', 'héllo 世界 🐾']) {
    assert.equal(
      message(() => new wasm.Tokenizer(name)),
      message(() => new node.Tokenizer(name)),
    )
    assert.equal(
      message(() => wasm.estimateSingleUser(name, 'x')),
      message(() => node.estimateSingleUser(name, 'x')),
    )
  }
  const [model] = node.requestModels()
  assert.equal(
    message(() => wasm.estimateSingleUser(model, '')),
    message(() => node.estimateSingleUser(model, '')),
  )
})
