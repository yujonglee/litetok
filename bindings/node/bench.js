// Time per call and throughput of Node native (`stopdividingbyfour/node`) and WASM (`stopdividingbyfour/wasm`) entries.
//
// Text shape is an axis because it decides what crossing into the build costs: V8 stores a
// string as one byte per character until it holds a character past Latin-1, then as UTF-16.
// A number measured on one shape says nothing about the others.

import { readFileSync } from 'node:fs'

import { withCodSpeed } from '@codspeed/tinybench-plugin'
import { Bench } from 'tinybench'
import * as node from 'stopdividingbyfour/node'
import * as wasm from 'stopdividingbyfour/wasm'

const shapes = [
  ['ascii', 'The quick brown fox jumps over the lazy dog, 12345 times! function foo(bar) { return bar + 1; }\n'],
  ['latin1', 'Le café déjà vu coûte 12345 francs, señor! function foo(bar) { return bar + 1; } über naïve\n'],
  ['utf16', 'The quick brown fox, 12345 times! こんにちは世界。 function foo(bar) { return bar + 1; }\n'],
]

const sizes = [16, 1 << 10, 16 << 10]
const entries = [
  ['node', node],
  ['wasm', wasm],
]

function repeated(sample, chars) {
  return sample.repeat(Math.ceil(chars / sample.length)).slice(0, chars)
}

const bench = withCodSpeed(new Bench({ time: 200 }))
const encoder = new TextEncoder()
const requests = new URL('../../crates/stopdividingbyfour-providers/tests/requests.json', import.meta.url)
const chats = JSON.parse(readFileSync(requests, 'utf8')).filter((input) => input.benchmark)

for (const [entryName, stopdividingbyfour] of entries) {
  const tokenizer = new stopdividingbyfour.TextTokenizer('o200k_base')

  for (const [shape, sample] of shapes) {
    for (const chars of sizes) {
      const text = repeated(sample, chars)
      bench.add(`${entryName}/countEstimate/${shape}/${chars}`, () => {
        tokenizer.countEstimate(text)
      })
    }
  }

  const bytes = encoder.encode(repeated(shapes[0][1], 16 << 10))
  bench.add(`${entryName}/countEstimate/bytes/16384`, () => {
    tokenizer.countEstimate(bytes)
  })

  const body = {
    model: 'claude-sonnet-5-5',
    messages: [{ role: 'user', content: repeated(shapes[0][1], 1024) }],
  }
  bench.add(`${entryName}/estimateMessages/${body.model}/1024`, () => {
    stopdividingbyfour.estimateMessages(body)
  })

  for (const { benchmark, body } of chats) {
    bench.add(`${entryName}/estimateChatCompletions/${benchmark}`, () =>
      stopdividingbyfour.estimateChatCompletions(body),
    )
  }

  const turns = Array.from({ length: 8 }, (_, i) => repeated(shapes[i % shapes.length][1], 1 << 10))
  bench.add(`${entryName}/prefix/8`, () => {
    const prefix = tokenizer.prefix()
    for (const turn of turns) {
      prefix.append(turn)
      prefix.estimate()
    }
  })
}

// Bind once so these cases measure the registry module's scan, outside snapshot validation.
const fixture = new URL('../../crates/stopdividingbyfour-providers/tests/registry.json', import.meta.url)
const registry = wasm.Registry.fromJson(readFileSync(fixture, 'utf8'))
const estimator = new wasm.Estimator({ registry })
const chars = 100 << 10
for (const [shape, sample] of shapes) {
  const text = repeated(sample, chars)
  bench.add(`wasm/registry/countEstimate/${shape}/${chars}`, () => {
    estimator.countEstimate('gpt-4o', text)
  })
}
const bytes = encoder.encode(repeated(shapes[0][1], chars))
bench.add(`wasm/registry/countEstimate/bytes/${bytes.length}`, () => {
  estimator.countEstimate('gpt-4o', bytes)
})

await bench.run()
console.table(bench.table())
