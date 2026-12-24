import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'

import binaryen from 'binaryen'
import * as main from 'stopdividingbyfour'
import { create } from './glue.js'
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

function makePngHeader(width, height, totalBytes = 24) {
  const buf = new Uint8Array(totalBytes)
  buf.set([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a], 0)
  const view = new DataView(buf.buffer)
  view.setUint32(8, 13, false)
  buf.set([0x49, 0x48, 0x44, 0x52], 12)
  view.setUint32(16, width, false)
  view.setUint32(20, height, false)
  return buf
}

function makeJpegWithLargeExif(width, height) {
  // Two 40 KB APP1 (EXIF) segments push SOF0 past one 64 KiB page of WASM memory.
  const app1Payload = 40000
  const app1SegLen = app1Payload + 2
  const sofLen = 11
  const total = 2 + 2 * (2 + app1SegLen) + (2 + sofLen) + 2
  const buf = new Uint8Array(total)
  const view = new DataView(buf.buffer)
  let offset = 0
  buf[offset++] = 0xff
  buf[offset++] = 0xd8
  for (let s = 0; s < 2; s++) {
    buf[offset++] = 0xff
    buf[offset++] = 0xe1
    view.setUint16(offset, app1SegLen, false)
    offset += app1SegLen
  }
  buf[offset++] = 0xff
  buf[offset++] = 0xc0
  view.setUint16(offset, sofLen, false)
  buf[offset + 2] = 8
  view.setUint16(offset + 3, height, false)
  view.setUint16(offset + 5, width, false)
  offset += sofLen
  buf[offset++] = 0xff
  buf[offset++] = 0xd9
  return buf
}

for (const [entry, stopdividingbyfour] of Object.entries({ node, wasm })) {
  test(`${entry}: best-effort estimation reports the actual weights and reason`, () => {
    for (const [model, estimator, fallback] of [
      ['grok-4.3-latest', 'grok-4.20', null],
      ['amazon.nova-2-lite-v1:0', 'o200k_base', 'no_estimator'],
      ['qwen3.7-plus', 'o200k_base', 'unknown_model'],
    ]) {
      const tokenizer = new stopdividingbyfour.TextTokenizer(estimator)
      for (const text of ['', 'Hello, 세계!', new Uint8Array([104, 105])]) {
        const count = tokenizer.countEstimate(text)
        assert.deepEqual(stopdividingbyfour.estimateText(model, text), { count, estimator, fallback })
      }
      if (fallback) assert.throws(() => stopdividingbyfour.TextTokenizer.fromModel(model), invalid)
    }
    assert.throws(() => stopdividingbyfour.estimateText('', 'hi'), invalid)
  })

  test(`${entry}: text tokenizer`, () => {
    const tokenizer = new stopdividingbyfour.TextTokenizer('o200k_base')
    assert.equal(tokenizer.name, 'o200k_base')
    assert.equal(tokenizer.family, 'bpe')
    assert.ok(tokenizer.countEstimate('Hello, world!') > 0)
    assert.equal(tokenizer.countEstimate(''), 0)
    assert.equal(String(tokenizer), 'TextTokenizer("o200k_base")')
    assert.equal(stopdividingbyfour.TextTokenizer.fromName('llama3').name, 'llama3')
    assert.equal(stopdividingbyfour.TextTokenizer.fromModel('gpt-4o').name, 'o200k_base')
    assert.ok(stopdividingbyfour.tokenizers().includes('o200k_base'))
  })

  test(`${entry}: provider-specific sampling and video frame metadata`, () => {
    const video = (id) => stopdividingbyfour.VideoCounter.fromModel(id)
    assert.equal(video('amazon.nova-pro-v1:0').count(1200000), 276480)
    const mimo = stopdividingbyfour.Model.fromId('mimo-v2.6-pro')
    assert.equal(mimo.countVideo(60000, undefined, undefined, true, { width: 1920, height: 1080 }), 17240)
    const qwen = video('qwen3-vl-plus')
    const source = { width: 1280, height: 720, sourceFrames: 318 }
    assert.equal(qwen.count(10600, 'default', 2, false, source), 6536)
    assert.equal(
      video('gpt-6.3-astra').count(2000, undefined, undefined, true, {
        width: 768,
        height: 432,
        sampledFrames: 4,
      }),
      1656,
    )
    assert.throws(() => qwen.count(10600), invalid)
    for (const width of [0, -1, 1.1, NaN, 2 ** 32]) {
      assert.throws(() => qwen.count(10600, 'default', 2, true, { ...source, width }), invalid)
    }
  })

  test(`${entry}: static video counter and model`, () => {
    const model = stopdividingbyfour.Model.fromId('gemini-3.5-flash')
    const counter = stopdividingbyfour.VideoCounter.fromModel(model.id)
    assert.equal(counter.name, model.video.name)
    assert.ok(stopdividingbyfour.videoSpecs().includes(counter.name))
    assert.equal(stopdividingbyfour.VideoCounter.fromName(counter.name).count(1000), 100)
    assert.equal(model.countVideo(2000, 'high', 0.5, false), 285)
    assert.equal(counter.count(1500, 'medium'), 188)
    assert.equal(counter.count(Number.MAX_SAFE_INTEGER, 'high', 24), 2147483647)
    const unsupported = new stopdividingbyfour.Model('gpt-4o')
    assert.equal(unsupported.video, null)
    assert.throws(() => unsupported.countVideo(1000), invalid)
    assert.throws(() => stopdividingbyfour.VideoCounter.fromModel('unknown'), invalid)
    assert.throws(() => new stopdividingbyfour.VideoCounter('unknown'), invalid)
    assert.throws(() => counter.count(1000, 'ultra_high'), invalid)
    for (const fps of [0, -1, 24.001, Infinity, NaN]) {
      assert.throws(() => model.countVideo(1000, 'default', fps), invalid)
    }
    for (const ms of [-1, 0.5, NaN, Number.MAX_SAFE_INTEGER + 1]) {
      assert.throws(() => counter.count(ms), invalid)
    }
  })

  test(`${entry}: multimodal model, image, audio, and header sniffing`, () => {
    assert.ok(stopdividingbyfour.imageSpecs().includes('openai-tile-85-170'))
    assert.ok(stopdividingbyfour.audioSpecs().includes('gemini-audio-32tps'))

    const gpt4o = new stopdividingbyfour.Model('gpt-4o')
    const gpt51 = new stopdividingbyfour.Model('gpt-5.1')
    const gpt54 = new stopdividingbyfour.Model('gpt-5.4')
    assert.equal(gpt4o.id, 'gpt-4o')
    assert.equal(gpt4o.text.name, 'o200k_base')
    assert.equal(gpt51.text.name, 'o200k_base')
    assert.equal(gpt54.text.name, 'o200k_base')
    assert.equal(gpt4o.image.name, 'openai-tile-85-170')
    assert.equal(gpt51.image.name, 'openai-tile-70-140')
    assert.equal(gpt54.image.name, 'openai-patch-gpt-5.4')
    assert.equal(gpt4o.countImage(1024, 1024, 'high'), 765)
    assert.equal(gpt4o.countImage(1024, 1024, 'low'), 85)
    assert.equal(gpt51.countImage(1024, 1024, 'high'), 630)

    const png = makePngHeader(1024, 1024)
    assert.deepEqual(stopdividingbyfour.imageDimensions(png), {
      width: 1024,
      height: 1024,
      format: 'png',
    })
    assert.equal(gpt4o.countImageBytes(png, 'high'), 765)
    assert.equal(stopdividingbyfour.ImageCounter.fromModel('gpt-4o').countBytes(png, 'low'), 85)

    const gemini = new stopdividingbyfour.Model('gemini-2.5-flash')
    assert.equal(gemini.audio.name, 'gemini-audio-32tps')
    assert.equal(gemini.countAudio(1000), 32)
    assert.equal(stopdividingbyfour.AudioCounter.fromModel('gemini-2.5-flash').count(1500), 48)

    for (const model of ['Qwen/Qwen-7B', 'no-such-model']) {
      assert.throws(() => new stopdividingbyfour.Model(model), { message: /^unknown model / })
    }
  })

  test(`${entry}: wrong input types carry InvalidArg`, () => {
    const api = stopdividingbyfour
    const tokenizer = api.TextTokenizer.fromModel('gpt-4o')
    const estimator = new api.Estimator()
    const model = new api.Model('gpt-4o')
    const video = api.VideoCounter.fromModel('gemini-3.5-flash')
    assert.throws(() => new api.Model(42), invalid)
    assert.throws(() => api.TextTokenizer.fromModel(null), invalid)
    assert.throws(() => api.estimateText(42, 'hi'), invalid)
    assert.throws(() => estimator.countEstimate(42, 'hi'), invalid)
    assert.throws(() => tokenizer.countEstimate(new Uint16Array(1)), invalid)
    assert.throws(() => tokenizer.prefix().append([]), invalid)
    assert.throws(() => api.estimateText('gpt-4o', null), invalid)
    assert.throws(() => estimator.countEstimate('gpt-4o', {}), invalid)
    assert.throws(() => api.imageDimensions('image'), invalid)
    assert.throws(() => model.image.countBytes('image'), invalid)
    assert.throws(() => model.countImageBytes('image'), invalid)
    assert.throws(() => model.countImage(100, 100, false), invalid)
    assert.throws(() => video.count('100'), invalid)
    assert.throws(() => video.count(100, 1), invalid)
    assert.throws(() => video.count(100, 'high', 1, 'yes'), invalid)
    assert.throws(() => video.count(100, 'high', 1, true, { width: '100' }), invalid)
  })

  test(`${entry}: invalid detail takes precedence over a malformed header`, () => {
    const model = new stopdividingbyfour.Model('gpt-4o')
    const bytes = new Uint8Array([1, 2, 3])
    const error = { ...invalid, message: /^invalid image detail "medium"/ }
    assert.throws(() => model.image.countBytes(bytes, 'medium'), error)
    assert.throws(() => model.countImageBytes(bytes, 'medium'), error)
  })

  test(`${entry}: media counts that are not numbers carry InvalidArg`, () => {
    const image = new stopdividingbyfour.ImageCounter(stopdividingbyfour.imageSpecs()[0])
    const audio = new stopdividingbyfour.AudioCounter(stopdividingbyfour.audioSpecs()[0])
    for (const value of ['100', undefined, null, 100n]) {
      assert.throws(() => image.count(value, 100), invalid)
      assert.throws(() => image.count(100, value), invalid)
      assert.throws(() => audio.count(value), invalid)
    }
  })

  test(`${entry}: prefix matches a full rescan`, () => {
    const tokenizer = new stopdividingbyfour.TextTokenizer('llama3')
    const prefix = tokenizer.prefix()
    assert.equal(prefix.estimate(), 0)
    prefix.append('Hello, ')
    const fork = prefix.fork()
    prefix.append('world!')
    assert.equal(prefix.estimate(), tokenizer.countEstimate('Hello, world!'))
    assert.equal(fork.estimate(), tokenizer.countEstimate('Hello, '))
  })

  test(`${entry}: interleaved prefixes, forks, and large buffer growth`, () => {
    const tokenizer = new stopdividingbyfour.TextTokenizer('o200k_base')
    const p1 = tokenizer.prefix()
    const p2 = tokenizer.prefix()
    const chunkA = 'alpha 🐾 '
    const chunkB = 'beta 日本語 '
    const largeChunk = 'const x = 12345; // grow linear memory\n'.repeat(5000)

    p1.append(chunkA)
    const f1 = p1.fork()
    p2.append(chunkB)
    const f1Inactive = p1.fork()
    const f2 = p2.fork()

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
    const tokenizer = new stopdividingbyfour.TextTokenizer('o200k_base')
    const encoder = new TextEncoder()
    for (const text of texts) {
      const bytes = encoder.encode(text)
      assert.equal(tokenizer.countEstimate(bytes), tokenizer.countEstimate(text))
      const [a, b] = [tokenizer.prefix(), tokenizer.prefix()]
      a.append(bytes)
      b.append(text)
      assert.equal(a.estimate(), b.estimate())
    }
    assert.ok(tokenizer.countEstimate(new Uint8Array([0xff, 0xfe, 0x41, 0xc3])) > 0)
  })

  test(`${entry}: errors carry InvalidArg`, () => {
    assert.throws(() => new stopdividingbyfour.TextTokenizer('nope'), invalid)
    assert.throws(() => new stopdividingbyfour.Model('nope'), invalid)
    assert.throws(() => new stopdividingbyfour.ImageCounter('nope'), invalid)
    assert.throws(() => new stopdividingbyfour.AudioCounter('nope'), invalid)
    assert.throws(() => new stopdividingbyfour.Model('gpt-4o').countImage(0, 100), invalid)
    assert.throws(() => stopdividingbyfour.imageDimensions(new Uint8Array([1, 2, 3])), invalid)
  })
}

// A string handed to the addon is transcoded by Node, slowly and silently. With no string
// parameter for text, an entry that forgets to encode fails instead.
test('the addon takes text as bytes only', () => {
  const declarations = readFileSync(new URL('native.d.ts', import.meta.url), 'utf8')
  const strings = new Set([...declarations.matchAll(/(\w+)\??: string\b/g)].map((match) => match[1]))
  assert.ok(!strings.has('text'), `native addon should not accept text as string: ${[...strings]}`)
  assert.throws(() => native.estimateText('gpt-4o', 'a string'))
})

test('the registry wasm includes the SIMD byte scan', () => {
  const registry = binaryen.readBinary(readFileSync(new URL('./registry.wasm', import.meta.url)))
  try {
    // The scalar fallback gives identical counts but lacks the scan's byte masks.
    assert.ok(registry.emitText().includes('(i8x16.bitmask'))
  } finally {
    registry.dispose()
  }
})

test('the bare import is the wasm entry', () => {
  assert.equal(main.TextTokenizer, wasm.TextTokenizer)
  assert.equal(main.Model, wasm.Model)
})

function outcome(call) {
  try {
    return call()
  } catch (error) {
    assert.equal(error.code, 'InvalidArg')
    return { code: error.code, message: error.message }
  }
}

test('wasm and node agree', () => {
  assert.deepEqual(wasm.tokenizers(), node.tokenizers())
  assert.deepEqual(wasm.imageSpecs(), node.imageSpecs())
  assert.deepEqual(wasm.audioSpecs(), node.audioSpecs())
  assert.deepEqual(wasm.videoSpecs(), node.videoSpecs())
  assert.deepEqual(wasm.requestModels(), node.requestModels())
  for (const name of node.tokenizers()) {
    const [a, b] = [new wasm.TextTokenizer(name), new node.TextTokenizer(name)]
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
  for (const spec of node.imageSpecs()) {
    const [a, b] = [new wasm.ImageCounter(spec), new node.ImageCounter(spec)]
    for (const detail of ['auto', 'low', 'high']) {
      assert.equal(a.count(1024, 768, detail), b.count(1024, 768, detail))
    }
  }
  for (const spec of node.audioSpecs()) {
    const [a, b] = [new wasm.AudioCounter(spec), new node.AudioCounter(spec)]
    assert.equal(a.count(12_345), b.count(12_345))
  }
  // Both dimensions are multiples of the 28- and 32-pixel processor grids.
  const dimensions = { width: 448, height: 224 }
  const clips = [
    [10600],
    [10600, 'low'],
    [10600, 'medium'],
    [10600, 'high', 0.5, false],
    [10600, 'default', 2],
    [10600, undefined, undefined, false],
    [10600, undefined, undefined, true, dimensions],
    [10600, 'default', undefined, true, { ...dimensions, sourceFrames: 318 }],
    [10600, undefined, undefined, false, { ...dimensions, sampledFrames: 8 }],
    [10600, undefined, 1, true, { ...dimensions, sampledFrames: 8 }],
    [10600, undefined, undefined, true, { width: 448 }],
    [10600, undefined, undefined, true, { ...dimensions, height: 0 }],
    [10600, undefined, undefined, true, { sourceFrames: 1.5 }],
    [10600, undefined, undefined, true, { sampledFrames: 2 ** 32 }],
    [10600, 'ultra_high'],
    [10600, 'default', 0],
    [10600, 'default', 24.001],
    [10600, 'default', NaN],
    [-1],
    [1.5],
    [Number.MAX_SAFE_INTEGER],
    [Number.MAX_SAFE_INTEGER + 1],
  ]
  for (const spec of node.videoSpecs()) {
    const [a, b] = [new wasm.VideoCounter(spec), new node.VideoCounter(spec)]
    let counted = false
    for (const args of clips) {
      const actual = outcome(() => a.count(...args))
      assert.deepEqual(
        actual,
        outcome(() => b.count(...args)),
        `${spec} ${JSON.stringify(args)}`,
      )
      if (typeof actual === 'number') counted = true
    }
    assert.ok(counted, `no successful video count for ${spec}`)
  }
  for (const model of [...node.requestModels(), 'gpt-4o', 'unknown']) {
    assert.deepEqual(
      outcome(() => wasm.TextTokenizer.fromModel(model).name),
      outcome(() => node.TextTokenizer.fromModel(model).name),
      model,
    )
  }
  for (const model of node.requestModels()) {
    for (const text of texts.slice(1)) {
      const body = { model, messages: [{ role: 'user', content: text }] }
      assert.deepEqual(wasm.estimateMessages(body), node.estimateMessages(body))
    }
  }
  const message = (call) => {
    try {
      call()
    } catch (error) {
      return error.message
    }
  }
  for (const name of ['nope', '', 'o200k base', 'a"b\\c', 'tab\there\nand\r\0', '\x01\x7f\x9f', 'héllo 世界 🐾']) {
    assert.equal(
      message(() => new wasm.TextTokenizer(name)),
      message(() => new node.TextTokenizer(name)),
    )
    assert.equal(
      message(() => wasm.estimateText(name, 'x')),
      message(() => node.estimateText(name, 'x')),
    )
  }
  for (const spec of node.imageSpecs()) {
    const [a, b] = [new wasm.ImageCounter(spec), new node.ImageCounter(spec)]
    for (const side of [1, 65_537, 2 ** 32 - 1]) assert.equal(a.count(side, side), b.count(side, side))
    for (const side of [0, -1, 1.5, NaN, Infinity, 2 ** 32]) {
      const [wasmMessage, nodeMessage] = [a, b].map((counter) => message(() => counter.count(side, 100)))
      assert.match(wasmMessage, /must be integers between/)
      assert.equal(wasmMessage, nodeMessage)
    }
    for (const counter of [a, b]) assert.throws(() => counter.count('100', 100))
  }
  for (const spec of node.audioSpecs()) {
    const [a, b] = [new wasm.AudioCounter(spec), new node.AudioCounter(spec)]
    for (const ms of [0, 1, Number.MAX_SAFE_INTEGER]) assert.equal(a.count(ms), b.count(ms))
    for (const ms of [-1, 1.5, NaN, Infinity, 1e20]) {
      const [wasmMessage, nodeMessage] = [a, b].map((counter) => message(() => counter.count(ms)))
      assert.match(wasmMessage, /must be an integer between/)
      assert.equal(wasmMessage, nodeMessage)
    }
  }
})

test('wasm and node sniff every prefix of a header alike', () => {
  const ascii = (text) => Uint8Array.from(text, (char) => char.charCodeAt(0))
  const exifJpeg = makeJpegWithLargeExif(3, 2)
  const files = [
    makePngHeader(3, 2),
    ascii('GIF89a\x03\0\x02\0'),
    ascii('RIFF\0\0\0\0WEBPVP8 \0\0\0\0\0\0\0\x9d\x01\x2a\x03\0\x02\0'),
    ascii('RIFF\0\0\0\0WEBPVP8L\0\0\0\0\x2f\x02\x40\0\0'),
    ascii('RIFF\0\0\0\0WEBPVP8X\0\0\0\0\0\0\0\0\x02\0\0\x01\0\0'),
    exifJpeg,
  ]
  const sniff = (api, bytes) => {
    try {
      return api.imageDimensions(bytes)
    } catch ({ code, message }) {
      return { code, message }
    }
  }
  for (const file of files) {
    const expected = sniff(node, file)
    assert.equal(expected.width, 3)
    assert.deepEqual(sniff(wasm, file), expected)
    const lengths = file === exifJpeg ? [0, 1, 2, 5, 600, 40_004, 40_006, 80_006, 80_012] : file.keys()
    for (const len of lengths) {
      const error = sniff(node, file.subarray(0, len))
      assert.equal(error.code, 'InvalidArg')
      assert.match(error.message, len === 0 ? /unrecognized/ : /truncated/)
      assert.deepEqual(sniff(wasm, file.subarray(0, len)), error)
    }
  }
})

test('wasm and node report malformed images and details alike', () => {
  const calls = [
    (api) => api.imageDimensions(new Uint8Array([1, 2, 3])),
    (api) => api.imageDimensions(makePngHeader(0, 1)),
    (api) => new api.ImageCounter('openai-tile-85-170').count(1, 1, 'medium'),
  ]
  for (const call of calls) {
    const [a, b] = [wasm, node].map((api) => {
      try {
        return call(api)
      } catch ({ code, message }) {
        return { code, message }
      }
    })
    assert.equal(b.code, 'InvalidArg')
    assert.deepEqual(a, b)
  }
})

test('large PNG and large-EXIF JPEG sniffing avoid unnecessary WASM memory growth', () => {
  const largePng = makePngHeader(1920, 1080, 2 * 1024 * 1024)
  const largeExifJpeg = makeJpegWithLargeExif(3840, 2160)

  for (const api of [node, wasm]) {
    assert.deepEqual(api.imageDimensions(largePng), { width: 1920, height: 1080, format: 'png' })
    assert.deepEqual(api.imageDimensions(largeExifJpeg), { width: 3840, height: 2160, format: 'jpeg' })
  }

  const wasmBytes = readFileSync(new URL('./stopdividingbyfour.wasm', import.meta.url))
  const instance = new WebAssembly.Instance(new WebAssembly.Module(wasmBytes))
  const fresh = create(instance)
  // Trigger initial arena allocation, then verify sniffing copies too little to grow it.
  assert.deepEqual(fresh.imageDimensions(makePngHeader(64, 64)), { width: 64, height: 64, format: 'png' })
  const bytesBefore = instance.exports.memory.buffer.byteLength
  assert.deepEqual(fresh.imageDimensions(largePng), { width: 1920, height: 1080, format: 'png' })
  assert.deepEqual(fresh.imageDimensions(largeExifJpeg), { width: 3840, height: 2160, format: 'jpeg' })
  assert.equal(instance.exports.memory.buffer.byteLength, bytesBefore)
})

test('wasm rejects oversized text before growing memory or changing a prefix', (t) => {
  const tokenizer = wasm.TextTokenizer.fromModel('gpt-4o')
  const prefix = tokenizer.prefix()
  prefix.append('hello')
  const before = prefix.estimate()
  const estimator = new wasm.Estimator()
  // Report the boundary length without allocating or copying a multi-GiB buffer.
  const bytes = Object.defineProperty(new Uint8Array(1), 'length', { value: 2 ** 31 })
  const grow = t.mock.method(WebAssembly.Memory.prototype, 'grow', () => assert.fail('unexpected growth'))
  const error = { ...invalid, message: 'text is longer than the estimator accepts' }
  assert.throws(() => tokenizer.countEstimate(bytes), error)
  assert.throws(() => prefix.append(bytes), error)
  assert.throws(() => wasm.estimateText('gpt-4o', bytes), error)
  assert.throws(() => estimator.countEstimate('gpt-4o', bytes), error)
  assert.equal(grow.mock.callCount(), 0)
  assert.equal(prefix.estimate(), before)
})
