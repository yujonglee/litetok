// The stopdividingbyfour API over an instance of the WebAssembly module built from `bindings/wasm`.

import { modelsJson, parseModels } from './models.js'
import { fetchEstimator, registryClass } from './registry.js'
import { chatCompletions, invalid, messages, responses, toJson } from './requests.js'

const PAGE = 1 << 16
const ENCODE_INTO_MAX = 4 << 20
// Short strings encode directly into WASM memory in JS, avoiding utf8Write / TextEncoder.encodeInto
// call overhead and (for TextEncoder) result object allocation.
const SHORT_UTF8_MAX = 24
// Node/Bun/Compat runtimes expose `Buffer.prototype.utf8Write`, which writes UTF-8 directly into
// a zero-copy view over WASM linear memory without allocating a `{ read, written }` result object.
const FastBuffer =
  typeof globalThis.Buffer === 'function' &&
  typeof globalThis.Buffer.from === 'function' &&
  typeof globalThis.Buffer.byteLength === 'function' &&
  typeof globalThis.Buffer.prototype?.utf8Write === 'function'
    ? globalThis.Buffer
    : null

function string(value) {
  if (typeof value !== 'string') throw new TypeError('expected a string or a Uint8Array')
  return value
}

// WebAssembly coerces its arguments, so a string or `undefined` would otherwise count.
function number(value) {
  if (typeof value !== 'number') throw invalid('expected a number')
  return value
}

function videoField(value) {
  if (value == null) return 0
  if (!Number.isInteger(value) || value < 1 || value > 0xffffffff) {
    throw invalid('expected a positive video dimension or frame count')
  }
  return value
}

// A name as Rust's `{:?}` prints it, so messages match the addon's. Rust also escapes
// characters Unicode has not assigned or does not print; those are left as they are here.
function debug(name) {
  const escapes = { '"': '\\"', '\\': '\\\\', '\n': '\\n', '\r': '\\r', '\t': '\\t', '\0': '\\0' }
  let out = ''
  for (const char of name) {
    const code = char.codePointAt(0)
    const control = code < 0x20 || (code >= 0x7f && code < 0xa0)
    out += escapes[char] ?? (control ? `\\u{${code.toString(16)}}` : char)
  }
  return `"${out}"`
}

// What the module returns in place of a count, as the module itself lists it.
class Statuses {
  #codes = new Map()
  #messages = new Map()

  constructor(lines) {
    for (const line of lines) {
      const [, code, name, message] = /^(\S+) (\S+) (.*)$/.exec(line)
      this.#codes.set(name, Number(code))
      this.#messages.set(Number(code), message)
    }
  }

  code(name) {
    const code = this.#codes.get(name)
    if (code === undefined) throw new Error(`the module has no status ${name}`)
    return code
  }

  checked(n) {
    if (n >= 0) return n
    throw invalid(this.#messages.get(n) || `unexpected status ${n}`)
  }
}

// Encodes a short BMP string directly into `dst` as UTF-8, returning the byte count, or `-1`
// when a surrogate is encountered so the caller can fall back to `TextEncoder.encodeInto`.
function encodeShortUtf8(text, dst) {
  let pos = 0
  for (let i = 0; i < text.length; i++) {
    const c = text.charCodeAt(i)
    if (c < 0x80) {
      dst[pos++] = c
    } else if (c < 0x800) {
      dst[pos++] = 0xc0 | (c >> 6)
      dst[pos++] = 0x80 | (c & 0x3f)
    } else if (c < 0xd800 || c >= 0xe000) {
      dst[pos++] = 0xe0 | (c >> 12)
      dst[pos++] = 0x80 | ((c >> 6) & 0x3f)
      dst[pos++] = 0x80 | (c & 0x3f)
    } else {
      return -1
    }
  }
  return pos
}

// Items a model's framing adds tokens for, by their code in the module's `joint_item`.
const FRAMED = ['system', 'message', 'tool', 'call', 'serial', 'any', 'named']

// Module-private slot storing an inactive `PrefixEstimate`'s serialized checkpoint bytes.
const STATE = Symbol('state')

// Owns the host-grown region of WASM linear memory: a 16-byte-aligned slot for the currently
// active prefix checkpoint followed by the scratch text buffer.
class Arena {
  #wasm
  #encoder
  #stateSize
  #statuses
  #seek
  #formats
  #sniffWindow
  #sniffResult
  #head
  #slot = 0
  #size = 0
  #textPtr = 0
  #stateView = new Uint8Array(0)
  #textView = new Uint8Array(0)
  #u32View = new Uint32Array(0)
  #textBuf = null
  #activePrefix = null

  constructor(wasm, encoder) {
    this.#wasm = wasm
    this.#encoder = encoder
    this.#stateSize = wasm.prefix_size()
    this.#sniffWindow = wasm.sniff_window()
    // Where `#u32View` holds the module's `SniffResult`: width, height, next offset.
    this.#sniffResult = wasm.sniff_result() >>> 2
    this.#head = (this.#stateSize + 15) & ~15
    const decoder = new TextDecoder()
    this.#statuses = new Statuses(this.readLines(wasm.statuses, decoder))
    this.#seek = this.#statuses.code('Seek')
    this.#formats = this.readLines(wasm.image_formats, decoder)
  }

  status(name) {
    return this.#statuses.code(name)
  }

  checked(n) {
    return this.#statuses.checked(n)
  }

  #refreshViews() {
    const buffer = this.#wasm.memory.buffer
    const textCap = this.#size - this.#head
    this.#stateView = new Uint8Array(buffer, this.#slot, this.#stateSize)
    this.#textPtr = this.#slot + this.#head
    this.#textView = new Uint8Array(buffer, this.#textPtr, textCap)
    this.#u32View = new Uint32Array(buffer)
    this.#textBuf = FastBuffer !== null ? FastBuffer.from(buffer, this.#textPtr, textCap) : null
  }

  #ensureSlot() {
    if (this.#stateView.length === 0) this.reserve(0)
  }

  reserve(len) {
    if (len <= this.#textView.length && this.#textView.length !== 0) return
    const buffer = this.#wasm.memory.buffer
    const end = buffer.byteLength
    if (this.#slot + this.#size !== end) {
      if (this.#activePrefix !== null) {
        this.#stateView = new Uint8Array(buffer, this.#slot, this.#stateSize)
        this.evictActive()
      }
      this.#slot = end
      this.#size = 0
    }
    const need = this.#head + len
    if (need > this.#size) {
      const pages = Math.ceil((need - this.#size) / PAGE)
      this.#wasm.memory.grow(pages)
      this.#size += pages * PAGE
    }
    this.#refreshViews()
  }

  evictActive() {
    const active = this.#activePrefix
    if (active === null) return
    const saved = active[STATE]
    if (saved === null) {
      active[STATE] = this.#stateView.slice()
    } else {
      saved.set(this.#stateView)
    }
    this.#activePrefix = null
  }

  activate(prefix) {
    if (this.#activePrefix === prefix) return
    this.#ensureSlot()
    this.evictActive()
    this.#stateView.set(prefix[STATE])
    this.#activePrefix = prefix
  }

  snapshot(prefix) {
    this.#ensureSlot()
    const src = this.#activePrefix === prefix ? this.#stateView : prefix[STATE]
    return src.slice()
  }

  initPrefix(prefix, tokenizerIndex) {
    this.#ensureSlot()
    this.evictActive()
    this.#wasm.prefix_new(tokenizerIndex, this.#slot)
    this.#activePrefix = prefix
  }

  writeText(text) {
    if (typeof text === 'string') {
      const n = text.length
      if (n === 0) return 0
      const most = n * 3
      if (n <= SHORT_UTF8_MAX) {
        if (most > this.#textView.length) this.reserve(most)
        const written = encodeShortUtf8(text, this.#textView)
        if (written >= 0) return written
        return this.#textBuf !== null
          ? this.#textBuf.utf8Write(text, 0)
          : this.#encoder.encodeInto(text, this.#textView).written
      }
      if (most <= ENCODE_INTO_MAX) {
        if (most > this.#textView.length) this.reserve(most)
        return this.#textBuf !== null
          ? this.#textBuf.utf8Write(text, 0)
          : this.#encoder.encodeInto(text, this.#textView).written
      }
      if (FastBuffer !== null) {
        const len = FastBuffer.byteLength(text, 'utf8')
        if (len > this.#textView.length) this.reserve(len)
        return this.#textBuf.utf8Write(text, 0)
      }
      const utf8 = this.#encoder.encode(text)
      if (utf8.length > this.#textView.length) this.reserve(utf8.length)
      this.#textView.set(utf8)
      return utf8.length
    }
    if (text instanceof Uint8Array) {
      const n = text.length
      if (n === 0) return 0
      if (n > this.#textView.length) this.reserve(n)
      this.#textView.set(text)
      return n
    }
    throw new TypeError('expected a string or a Uint8Array')
  }

  countEstimate(tokenizerIndex, text) {
    const len = this.writeText(text)
    return this.checked(this.#wasm.count_estimate(tokenizerIndex, this.#textPtr, len))
  }

  // Scores the texts of one request together and adds the model's framing of its items. `framing`
  // replaces values of the model's, as `parseModels` lists them.
  estimateJoint(modelIndex, items, texts, framing = []) {
    this.#wasm.joint_new(modelIndex)
    const fields = this.#wasm.joint_framing() >>> 2
    for (const [field, value] of framing) this.#u32View[fields + field] = value
    for (const text of texts) {
      const len = this.writeText(text)
      this.checked(this.#wasm.joint_add(this.#textPtr, len))
    }
    // Consecutive Responses calls form one turn only for whole-request estimators.
    let inCalls = false
    for (const { kind, name, responseCall, inputs = Number(name !== undefined) } of items) {
      if (kind === 'message') {
        if (inCalls && responseCall) continue
        inCalls = responseCall
      }
      const code = FRAMED.indexOf(kind)
      if (code >= 0) this.#wasm.joint_item(code, inputs)
    }
    return { text: this.#wasm.joint_text(), overhead: this.#wasm.joint_overhead() }
  }

  resolveModel(fn, model) {
    const len = this.writeText(string(model))
    return fn(this.#textPtr, len)
  }

  audioDuration(bytes, format) {
    this.#ensureSlot()
    const len = this.writeText(bytes)
    return this.checked(this.#wasm.sniff_audio(format === 'mp3', this.#textPtr, len))
  }

  imageDimensions(bytes) {
    if (!(bytes instanceof Uint8Array)) throw new TypeError('expected a Uint8Array')
    this.#ensureSlot()
    let next = 0
    let code
    do {
      const offset = next
      const len = this.writeText(bytes.subarray(offset, offset + this.#sniffWindow))
      code = this.#wasm.sniff_image(offset, this.#textPtr, len)
      next = this.#u32View[this.#sniffResult + 2]
    } while (code === this.#seek)
    const format = this.#formats[this.checked(code)]
    return { width: this.#u32View[this.#sniffResult], height: this.#u32View[this.#sniffResult + 1], format }
  }

  appendPrefix(prefix, suffix) {
    const len = this.writeText(suffix)
    this.activate(prefix)
    this.checked(this.#wasm.prefix_append(this.#slot, this.#textPtr, len))
  }

  estimatePrefix(prefix) {
    this.activate(prefix)
    return this.#wasm.prefix_estimate(this.#slot)
  }

  readLines(write, decoder) {
    this.reserve(1024)
    let len = write(this.#textPtr, this.#size - this.#head)
    if (len > this.#size - this.#head) {
      this.reserve(len)
      len = write(this.#textPtr, this.#size - this.#head)
    }
    return decoder.decode(this.#textView.subarray(0, len)).split('\n').filter(Boolean)
  }
}

export function create(instance, loadRegistry) {
  const wasm = instance.exports
  const arena = new Arena(wasm, FastBuffer !== null ? null : new TextEncoder())
  const decoder = new TextDecoder()
  const key = Symbol()

  const rows = arena.readLines(wasm.tokenizers, decoder).map((line) => line.split(' '))
  const names = rows.map(([name]) => name)
  const nameIndex = new Map(names.map((name, i) => [name, i]))
  const modelRows = arena.readLines(wasm.request_models, decoder).map((line) => line.split(' '))
  const models = modelRows.map(([model]) => model)
  const modelIndex = new Map(models.map((model, i) => [model, i]))
  const imgSpecs = arena.readLines(wasm.image_specs, decoder)
  const imgSpecIndex = new Map(imgSpecs.map((name, i) => [name, i]))
  const audSpecs = arena.readLines(wasm.audio_specs, decoder)
  const audSpecIndex = new Map(audSpecs.map((name, i) => [name, i]))

  const videoSpecs = arena.readLines(wasm.video_specs, decoder)
  const videoSpecIndex = new Map(videoSpecs.map((name, i) => [name, i]))
  const videoResolutions = arena.readLines(wasm.video_resolutions, decoder)
  const invalidVideo = arena.status('InvalidVideo')

  const detailIndex = new Map(arena.readLines(wasm.image_details, decoder).map((name, i) => [name, i]))
  const textUncompiled = arena.status('TextUncompiled')

  function detailCode(detail) {
    const code = detailIndex.get(detail ?? 'auto')
    if (code === undefined) {
      throw invalid(`invalid image detail ${debug(String(detail))}; expected "auto", "low", or "high"`)
    }
    return code
  }

  class PrefixEstimate {
    constructor(given, state) {
      if (given !== key) throw new TypeError('use TextTokenizer.prefix()')
      this[STATE] = state
    }

    append(suffix) {
      arena.appendPrefix(this, suffix)
    }

    estimate() {
      return arena.estimatePrefix(this)
    }

    fork() {
      return new PrefixEstimate(key, arena.snapshot(this))
    }
  }

  class TextTokenizer {
    #index

    constructor(name) {
      if (name === key) return
      const index = nameIndex.get(string(name))
      if (index === undefined) {
        throw invalid(`unknown tokenizer ${debug(name)}; supported: ${names.join(', ')}`)
      }
      this.#index = index
    }

    static #fromIndex(index) {
      const tok = new TextTokenizer(key)
      tok.#index = index
      return tok
    }

    static fromName(name) {
      return new TextTokenizer(name)
    }

    static fromModel(model) {
      const index = arena.resolveModel(wasm.text_tokenizer_for_model, model)
      if (index === textUncompiled) {
        const [tokenizer] = arena.readLines(wasm.error_detail, decoder)
        throw invalid(`model ${debug(model)} uses tokenizer ${debug(tokenizer)}, which this build does not include`)
      }
      if (index < 0) throw invalid(`unknown model ${debug(model)}`)
      return TextTokenizer.#fromIndex(index)
    }

    get name() {
      return rows[this.#index][0]
    }

    get family() {
      return rows[this.#index][1]
    }

    toString() {
      return `TextTokenizer(${JSON.stringify(this.name)})`
    }

    countEstimate(text) {
      return arena.countEstimate(this.#index, text)
    }

    prefix() {
      const prefix = new PrefixEstimate(key, null)
      arena.initPrefix(prefix, this.#index)
      return prefix
    }
  }

  class ImageCounter {
    #index

    constructor(name) {
      if (name === key) return
      const index = imgSpecIndex.get(string(name))
      if (index === undefined) {
        throw invalid(`unknown image spec ${debug(name)}; supported: ${imgSpecs.join(', ')}`)
      }
      this.#index = index
    }

    static #fromIndex(index) {
      const counter = new ImageCounter(key)
      counter.#index = index
      return counter
    }

    static fromName(name) {
      return new ImageCounter(name)
    }

    static fromModel(model) {
      const index = arena.resolveModel(wasm.image_spec_for_model, model)
      if (index < 0) throw invalid(`model ${debug(model)} does not support image token counting`)
      return ImageCounter.#fromIndex(index)
    }

    get name() {
      return imgSpecs[this.#index]
    }

    count(width, height, detail) {
      const code = detailCode(detail)
      return arena.checked(wasm.count_image(this.#index, number(width), number(height), code))
    }

    countBytes(bytes, detail) {
      const dims = arena.imageDimensions(bytes)
      return this.count(dims.width, dims.height, detail)
    }
  }

  class AudioCounter {
    #index

    constructor(name) {
      if (name === key) return
      const index = audSpecIndex.get(string(name))
      if (index === undefined) {
        throw invalid(`unknown audio spec ${debug(name)}; supported: ${audSpecs.join(', ')}`)
      }
      this.#index = index
    }

    static #fromIndex(index) {
      const counter = new AudioCounter(key)
      counter.#index = index
      return counter
    }

    static fromName(name) {
      return new AudioCounter(name)
    }

    static fromModel(model) {
      const index = arena.resolveModel(wasm.audio_spec_for_model, model)
      if (index < 0) throw invalid(`model ${debug(model)} does not support audio token counting`)
      return AudioCounter.#fromIndex(index)
    }

    get name() {
      return audSpecs[this.#index]
    }

    count(durationMs) {
      return arena.checked(wasm.count_audio(this.#index, number(durationMs)))
    }
  }

  class VideoCounter {
    #index

    constructor(name) {
      if (name === key) return
      const index = videoSpecIndex.get(string(name))
      if (index === undefined) {
        throw invalid(`unknown video spec ${debug(name)}; supported: ${videoSpecs.join(', ')}`)
      }
      this.#index = index
    }

    static #fromIndex(index) {
      const counter = new VideoCounter(key)
      counter.#index = index
      return counter
    }

    static fromName(name) {
      return new VideoCounter(name)
    }

    static fromModel(model) {
      const index = arena.resolveModel(wasm.video_spec_for_model, model)
      if (index < 0) throw invalid(`model ${debug(model)} does not support video token counting`)
      return VideoCounter.#fromIndex(index)
    }

    get name() {
      return videoSpecs[this.#index]
    }

    count(durationMs, resolution, fps, includeAudio, metadata) {
      const code = videoResolutions.indexOf(resolution ?? 'default')
      const audio = includeAudio ?? true
      if (typeof audio !== 'boolean') throw invalid('expected a boolean')
      if (fps === 0) arena.checked(arena.status('InvalidVideoFps'))
      if (metadata != null && typeof metadata !== 'object') throw invalid('expected video metadata')
      const result = wasm.count_video(
        this.#index,
        number(durationMs),
        code,
        number(fps ?? 0),
        audio,
        videoField(metadata?.width),
        videoField(metadata?.height),
        videoField(metadata?.sourceFrames),
        videoField(metadata?.sampledFrames),
      )
      if (result === invalidVideo) throw invalid(arena.readLines(wasm.error_detail, decoder)[0])
      return arena.checked(result)
    }
  }

  class Model {
    #id
    #text
    #image
    #audio
    #video

    constructor(id) {
      const modelId = string(id)
      const textIdx = arena.resolveModel(wasm.text_tokenizer_for_model, modelId)
      const imageIdx = arena.resolveModel(wasm.image_spec_for_model, modelId)
      const audioIdx = arena.resolveModel(wasm.audio_spec_for_model, modelId)
      const videoIdx = arena.resolveModel(wasm.video_spec_for_model, modelId)
      if (textIdx < 0 && textIdx !== textUncompiled && imageIdx < 0 && audioIdx < 0 && videoIdx < 0) {
        throw invalid(`unknown model ${debug(modelId)}`)
      }
      this.#id = modelId
      this.#text = textIdx >= 0 ? TextTokenizer.fromName(names[textIdx]) : null
      this.#image = imageIdx >= 0 ? ImageCounter.fromName(imgSpecs[imageIdx]) : null
      this.#audio = audioIdx >= 0 ? AudioCounter.fromName(audSpecs[audioIdx]) : null
      this.#video = videoIdx >= 0 ? VideoCounter.fromName(videoSpecs[videoIdx]) : null
    }

    static fromId(id) {
      return new Model(id)
    }

    get id() {
      return this.#id
    }

    get text() {
      return this.#text
    }

    get image() {
      return this.#image
    }

    get audio() {
      return this.#audio
    }

    get video() {
      return this.#video
    }

    countImage(width, height, detail) {
      if (this.#image === null) {
        throw invalid(`model ${debug(this.#id)} does not support image token counting`)
      }
      return this.#image.count(width, height, detail)
    }

    countImageBytes(bytes, detail) {
      if (this.#image === null) {
        throw invalid(`model ${debug(this.#id)} does not support image token counting`)
      }
      return this.#image.countBytes(bytes, detail)
    }

    countAudio(durationMs) {
      if (this.#audio === null) {
        throw invalid(`model ${debug(this.#id)} does not support audio token counting`)
      }
      return this.#audio.count(durationMs)
    }

    countVideo(durationMs, resolution, fps, includeAudio, metadata) {
      if (this.#video === null) {
        throw invalid(`model ${debug(this.#id)} does not support video token counting`)
      }
      return this.#video.count(durationMs, resolution, fps, includeAudio, metadata)
    }
  }

  function estimateTexts(model, custom, { items, framing, defaultSettings }) {
    const sent = items.filter((item) => item.kind === 'message')
    const texts = items.flatMap(({ kind, text, name }) => (kind === 'message' ? (name ?? []) : (text ?? [])))
    const index = custom?.index ?? modelIndex.get(model.id)
    if (index !== undefined) {
      const [message] = sent
      const rest = items.filter((item) => item.kind !== 'message' && item.text !== '')
      return {
        ...arena.estimateJoint(index, items, texts, custom?.values),
        // The one model and request shape the estimator was trained on.
        calibrated:
          custom === undefined &&
          Boolean(wasm.matches_training(index)) &&
          defaultSettings &&
          sent.length === 1 &&
          message.role === 'user' &&
          message.name === undefined &&
          items.length === 2 &&
          rest.length === 1 &&
          rest[0].kind === 'text',
      }
    }
    texts.push(...sent.map((message) => message.role))
    if (model.text === null && texts.length > 0) {
      throw invalid(`model ${debug(model.id)} does not support text token counting`)
    }
    const names = sent.filter((message) => message.name !== undefined).length
    return {
      text: texts.reduce((sum, text) => sum + model.text.countEstimate(text), 0),
      overhead: framing.perMessage * sent.length + framing.perName * names + framing.reply,
      calibrated: false,
    }
  }

  const estimateWith = (read, customModels) => (body) => {
    const parsed = JSON.parse(toJson(body))
    if (typeof parsed !== 'object' || parsed === null || Array.isArray(parsed)) {
      throw invalid('invalid request body: expected an object')
    }
    const request = read(parsed)
    const images = []
    const durations = []
    for (const item of request.items) {
      try {
        if (item.kind === 'image') images.push([arena.imageDimensions(item.bytes), item.detail])
        if (item.kind === 'audio') durations.push(arena.audioDuration(item.bytes, item.format))
      } catch (error) {
        throw invalid(`${item.path}: ${error.message}`)
      }
    }
    if (request.error !== undefined) throw request.error
    const custom = customModels?.get(request.model)
    const model = new Model(custom === undefined ? request.model : models[custom.index])
    const { text, overhead, calibrated } = estimateTexts(model, custom, request)
    if (images.length > 0 && model.image === null) {
      throw invalid(`model ${debug(request.model)} does not support image token counting`)
    }
    const image = images.reduce((sum, [{ width, height }, detail]) => sum + model.image.count(width, height, detail), 0)
    if (durations.length > 0 && model.audio === null) {
      throw invalid(`model ${debug(request.model)} does not support audio token counting`)
    }
    const audio = durations.reduce((sum, ms) => sum + model.audio.count(ms), 0)
    return { total: text + image + audio + overhead, text, image, audio, overhead, calibrated }
  }

  const fallbackReasons = [null, 'no_estimator', 'unknown_model']
  function estimateText(model, text) {
    const result = arena.resolveModel(wasm.text_estimator_for_model, model)
    if (result < 0) throw invalid(`unknown model ${debug(model)}`)
    const index = result >>> 2
    return { count: arena.countEstimate(index, text), estimator: rows[index][2], fallback: fallbackReasons[result & 3] }
  }

  // Keep the allocator and serde separate from the no_std counting ABI. Compile
  // once on first fetch, and let GC reclaim the entire generation with its owner.
  let registryModule
  function bind(json, models) {
    registryModule ??= loadRegistry()
    const sdk = new WebAssembly.Instance(registryModule).exports
    const encoder = new TextEncoder()
    const decoder = new TextDecoder()
    function write(index, value) {
      const bytes = value instanceof Uint8Array ? value : encoder.encode(string(value))
      if (bytes.length > 0x7fffffff) throw invalid('input too long')
      const ptr = sdk.input(index, bytes.length)
      new Uint8Array(sdk.memory.buffer, ptr, bytes.length).set(bytes)
    }
    function run(operation, first, second) {
      write(0, first)
      write(1, operation >= 3 ? '' : second)
      const length = sdk.run(operation)
      const result = JSON.parse(decoder.decode(new Uint8Array(sdk.memory.buffer, sdk.output(), length)))
      if (result.error) throw invalid(result.error)
      return result
    }
    return { version: run(0, json, models), run }
  }

  const Registry = registryClass((json) => bind(json, '[]').version)

  class Estimator {
    #bound
    #models
    #registryVersion
    #registryError

    constructor(options, fetchError = null) {
      const json = modelsJson(options)
      const registry = options?.registry
      if (registry) this.#bound = bind(registry.json, json)
      else this.#models = parseModels(json, modelIndex, debug)
      this.#registryVersion = registry?.version ?? null
      this.#registryError = fetchError
    }

    static fetch(options) {
      return fetchEstimator(Estimator, Registry, options)
    }

    get registryVersion() {
      return this.#registryVersion
    }

    get registryError() {
      return this.#registryError
    }

    countEstimate(model, text) {
      if (this.#bound) return this.#bound.run(1, string(model), text)
      const custom = this.#models.get(string(model))
      const resolved = new Model(custom === undefined ? model : models[custom.index])
      if (resolved.text === null) {
        throw invalid(`model ${debug(model)} does not support text token counting`)
      }
      return resolved.text.countEstimate(text)
    }

    estimateMessages(body) {
      if (this.#bound) return this.#bound.run(3, toJson(body))
      return estimateWith(messages, this.#models)(body)
    }

    estimateChatCompletions(body) {
      if (this.#bound) return this.#bound.run(4, toJson(body))
      return estimateWith(chatCompletions, this.#models)(body)
    }

    estimateResponses(body) {
      if (this.#bound) return this.#bound.run(5, toJson(body))
      return estimateWith(responses, this.#models)(body)
    }
  }

  return {
    AudioCounter,
    VideoCounter,
    Estimator,
    Registry,
    ImageCounter,
    Model,
    PrefixEstimate,
    TextTokenizer,
    audioSpecs: () => [...audSpecs],
    videoSpecs: () => [...videoSpecs],
    estimateChatCompletions: estimateWith(chatCompletions),
    estimateMessages: estimateWith(messages),
    estimateResponses: estimateWith(responses),
    estimateText,
    imageDimensions: (bytes) => arena.imageDimensions(bytes),
    imageSpecs: () => [...imgSpecs],
    requestModels: () => [...models],
    tokenizers: () => [...names],
  }
}
