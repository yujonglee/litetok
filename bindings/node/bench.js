// Time per call and throughput of `countEstimate`, for each entry.
//
// Text shape is an axis because it decides what crossing into the build costs: V8 stores a
// string as one byte per character until it holds a character past Latin-1, then as UTF-16.
// A number measured on one shape says nothing about the others.

import * as node from 'litetok/node'
import * as wasm from 'litetok/wasm'

const shapes = {
  ASCII: 'The quick brown fox jumps over the lazy dog, 12345 times! function foo(bar) { return bar + 1; }\n',
  'Latin-1': 'Le café déjà vu coûte 12345 francs, señor! function foo(bar) { return bar + 1; } über naïve\n',
  'past Latin-1': 'The quick brown fox, 12345 times! こんにちは世界。 function foo(bar) { return bar + 1; }\n',
}
const sizes = { '16 chars': 16, '1 K chars': 1 << 10, '100 K chars': 100 << 10 }
const entries = { 'litetok/node': node, 'litetok/wasm': wasm }

function nanoseconds(call) {
  for (let i = 0; i < 2000; i++) call()
  let calls = 0
  const start = process.hrtime.bigint()
  while (process.hrtime.bigint() - start < 300_000_000n) {
    for (let i = 0; i < 50; i++) call()
    calls += 50
  }
  return Number(process.hrtime.bigint() - start) / calls
}

const rows = {}
for (const [shape, sample] of Object.entries(shapes)) {
  for (const [size, chars] of Object.entries(sizes)) {
    const text = sample.repeat(Math.ceil(chars / sample.length)).slice(0, chars)
    const megabytes = Buffer.byteLength(text) / 1e6
    const row = {}
    for (const [entry, litetok] of Object.entries(entries)) {
      const tokenizer = new litetok.Tokenizer('o200k_base')
      const ns = nanoseconds(() => tokenizer.countEstimate(text))
      row[entry] = `${ns.toFixed(0)} ns, ${(megabytes / (ns / 1e9)).toFixed(0)} MB/s`
    }
    rows[`${shape}, ${size}`] = row
  }
}
console.table(rows)
