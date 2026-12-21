// The stopdividingbyfour API over an instance of the WebAssembly module built from `bindings/wasm`.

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
// What the module returns in place of a count.
const TOO_LONG = -1
const EMPTY = -2

function invalid(message) {
  return Object.assign(new Error(message), { code: 'InvalidArg' })
}

function string(value) {
  if (typeof value !== 'string') throw new TypeError('expected a string or a Uint8Array')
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

function checked(n) {
  if (n >= 0) return n
  if (n === TOO_LONG) throw invalid('text is longer than the estimator accepts')
  if (n === EMPTY) throw invalid('expected a nonempty user message')
  return n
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

// Module-private slot storing an inactive `PrefixEstimate`'s serialized checkpoint bytes.
const STATE = Symbol('state')

// Owns the host-grown region of WASM linear memory: a 16-byte-aligned slot for the currently
// active prefix checkpoint followed by the scratch text buffer.
//
// Invariants:
// - Buffer views are refreshed in one place (`#refreshViews`) whenever linear memory grows, so
//   `#stateView` and `#textView` always reference the live `wasm.memory.buffer`.
// - Every `PrefixEstimate` is either active (`#activePrefix === prefix`, authoritative bytes in
//   `#slot`) or inactive (authoritative bytes in `prefix[STATE]`). All ownership transitions go
//   through `activate`, `evictActive`, `initPrefix`, and `snapshot`.
class Arena {
  #wasm
  #encoder
  #stateSize
  #head
  #slot = 0
  #size = 0
  #textPtr = 0
  #stateView = new Uint8Array(0)
  #textView = new Uint8Array(0)
  #textBuf = null
  #activePrefix = null

  constructor(wasm, encoder) {
    this.#wasm = wasm
    this.#encoder = encoder
    this.#stateSize = wasm.prefix_size()
    this.#head = (this.#stateSize + 15) & ~15
  }

  #refreshViews() {
    const buffer = this.#wasm.memory.buffer
    const textCap = this.#size - this.#head
    this.#stateView = new Uint8Array(buffer, this.#slot, this.#stateSize)
    this.#textPtr = this.#slot + this.#head
    this.#textView = new Uint8Array(buffer, this.#textPtr, textCap)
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

  // Writes `text` as UTF-8 into the scratch buffer at `#textPtr` and returns its byte length.
  // Short BMP strings encode directly in JS; longer strings write in place via `Buffer.utf8Write`
  // (when available) or `TextEncoder.encodeInto` up to `ENCODE_INTO_MAX`, and very long strings
  // measure/encode first to reserve only their exact length.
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
    return checked(this.#wasm.count_estimate(tokenizerIndex, this.#textPtr, len))
  }

  estimateSingleUser(modelIndex, text) {
    const len = this.writeText(text)
    return checked(this.#wasm.estimate_single_user(modelIndex, this.#textPtr, len))
  }

  appendPrefix(prefix, suffix) {
    const len = this.writeText(suffix)
    this.activate(prefix)
    checked(this.#wasm.prefix_append(this.#slot, this.#textPtr, len))
  }

  estimatePrefix(prefix) {
    this.activate(prefix)
    return this.#wasm.prefix_estimate(this.#slot)
  }

  // The lines `write(ptr, cap)` leaves in the text buffer. It returns their length, which is
  // more than `cap` when they did not fit.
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

export function create(instance) {
  const wasm = instance.exports
  const arena = new Arena(wasm, FastBuffer !== null ? null : new TextEncoder())
  const decoder = new TextDecoder()
  const key = Symbol()

  const rows = arena.readLines(wasm.tokenizers, decoder).map((line) => line.split(' '))
  const names = rows.map(([name]) => name)
  const nameIndex = new Map(names.map((name, i) => [name, i]))
  const models = arena.readLines(wasm.request_models, decoder)
  const modelIndex = new Map(models.map((model, i) => [model, i]))

  // A checkpoint lives in JavaScript as its bytes, so it is garbage collected like any object.
  // The most recently used checkpoint stays live in the arena's slot to avoid redundant copies
  // across back-to-back `append` and `estimate` calls.
  class PrefixEstimate {
    constructor(given, state) {
      if (given !== key) throw new TypeError('use Tokenizer.prefix()')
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

  class Tokenizer {
    #index

    constructor(name) {
      const index = nameIndex.get(string(name))
      if (index === undefined) {
        throw invalid(`unknown tokenizer ${debug(name)}; supported: ${names.join(', ')}`)
      }
      this.#index = index
    }

    static fromName(name) {
      return new Tokenizer(name)
    }

    get name() {
      return rows[this.#index][0]
    }

    get family() {
      return rows[this.#index][1]
    }

    toString() {
      return `Tokenizer(${JSON.stringify(this.name)})`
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

  return {
    PrefixEstimate,
    Tokenizer,
    estimateSingleUser(model, text) {
      const index = modelIndex.get(string(model))
      if (index === undefined) throw invalid(`unknown single-user-message model ${debug(model)}`)
      return arena.estimateSingleUser(index, text)
    },
    requestModels: () => [...models],
    tokenizers: () => [...names],
  }
}
