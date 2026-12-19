// The litetok API over an instance of the WebAssembly module built from `bindings/wasm`.

const PAGE = 1 << 16
const ENCODE_INTO_MAX = 4 << 20
// Short strings encode directly into WASM memory in JS, avoiding TextEncoder.encodeInto's
// C++ boundary crossing and result object allocation.
const SHORT_UTF8_MAX = 24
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

export function create(instance) {
  const wasm = instance.exports
  const encoder = new TextEncoder()
  const decoder = new TextDecoder()
  const key = Symbol()

  const checked = (n) => {
    if (n >= 0) return n
    if (n === TOO_LONG) throw invalid('text is longer than the estimator accepts')
    if (n === EMPTY) throw invalid('expected a nonempty user message')
    return n
  }

  // The module has no allocator. This code grows the memory and owns what it grew: a slot for
  // whichever prefix checkpoint is in use, then the text. Nothing else grows the memory, so
  // more room extends the same region; if something had, the region starts over at the end.
  const stateSize = wasm.prefix_size()
  const head = (stateSize + 15) & ~15
  let slot = 0
  let size = 0
  let textPtr = 0
  let stateView = new Uint8Array(0)
  let textView = new Uint8Array(0)
  let activePrefix = null
  let flushActive = () => {}

  function reserve(len) {
    const need = head + len
    if (len <= textView.length && textView.length !== 0) return
    const buf = wasm.memory.buffer
    const end = buf.byteLength
    if (slot + size !== end) {
      if (activePrefix !== null) {
        stateView = new Uint8Array(buf, slot, stateSize)
        flushActive()
      }
      slot = end
      size = 0
    }
    if (need > size) {
      const pages = Math.ceil((need - size) / PAGE)
      wasm.memory.grow(pages)
      size += pages * PAGE
    }
    const next = wasm.memory.buffer
    stateView = new Uint8Array(next, slot, stateSize)
    textPtr = slot + head
    textView = new Uint8Array(next, textPtr, size - head)
  }

  // Writes `text` as UTF-8 into the module's memory at `textPtr` and returns its byte length.
  // Short BMP strings encode directly in JS; longer strings use `encodeInto` in place up to
  // `ENCODE_INTO_MAX`, and very long strings are encoded first to reserve only their exact length.
  function writeText(text) {
    if (typeof text === 'string') {
      const n = text.length
      if (n === 0) return 0
      const most = n * 3
      if (n <= SHORT_UTF8_MAX) {
        if (most > textView.length) reserve(most)
        const dst = textView
        let pos = 0
        for (let i = 0; i < n; i++) {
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
            return encoder.encodeInto(text, dst).written
          }
        }
        return pos
      }
      if (most <= ENCODE_INTO_MAX) {
        if (most > textView.length) reserve(most)
        return encoder.encodeInto(text, textView).written
      }
      const utf8 = encoder.encode(text)
      if (utf8.length > textView.length) reserve(utf8.length)
      textView.set(utf8)
      return utf8.length
    }
    if (text instanceof Uint8Array) {
      const n = text.length
      if (n === 0) return 0
      if (n > textView.length) reserve(n)
      textView.set(text)
      return n
    }
    throw new TypeError('expected a string or a Uint8Array')
  }

  // The lines `write(ptr, cap)` leaves in the text buffer. It returns their length, which is
  // more than `cap` when they did not fit.
  function lines(write) {
    reserve(1024)
    let len = write(textPtr, size - head)
    if (len > size - head) {
      reserve(len)
      len = write(textPtr, size - head)
    }
    return decoder.decode(textView.subarray(0, len)).split('\n').filter(Boolean)
  }

  const rows = lines(wasm.tokenizers).map((line) => line.split(' '))
  const names = rows.map(([name]) => name)
  const nameIndex = new Map(names.map((name, i) => [name, i]))
  const models = lines(wasm.request_models)
  const modelIndex = new Map(models.map((model, i) => [model, i]))

  // A checkpoint lives in JavaScript as its bytes, so it is garbage collected like any object.
  // The most recently used checkpoint stays live in `slot` to avoid redundant copies across
  // back-to-back `append` and `estimate` calls.
  class PrefixEstimate {
    #state

    static {
      flushActive = () => {
        if (activePrefix !== null) {
          if (activePrefix.#state === null) {
            activePrefix.#state = stateView.slice()
          } else {
            activePrefix.#state.set(stateView)
          }
          activePrefix = null
        }
      }
    }

    constructor(given, state) {
      if (given !== key) throw new TypeError('use Tokenizer.prefix()')
      this.#state = state
    }

    append(suffix) {
      const len = writeText(suffix)
      if (activePrefix !== this) {
        if (stateView.length === 0) reserve(0)
        flushActive()
        stateView.set(this.#state)
        activePrefix = this
      }
      checked(wasm.prefix_append(slot, textPtr, len))
    }

    estimate() {
      if (activePrefix !== this) {
        if (stateView.length === 0) reserve(0)
        flushActive()
        stateView.set(this.#state)
        activePrefix = this
      }
      return wasm.prefix_estimate(slot)
    }

    fork() {
      if (stateView.length === 0) reserve(0)
      const src = activePrefix === this ? stateView : this.#state
      return new PrefixEstimate(key, src.slice())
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
      const len = writeText(text)
      return checked(wasm.count_estimate(this.#index, textPtr, len))
    }

    prefix() {
      if (stateView.length === 0) reserve(0)
      flushActive()
      wasm.prefix_new(this.#index, slot)
      const prefix = new PrefixEstimate(key, null)
      activePrefix = prefix
      return prefix
    }
  }

  return {
    PrefixEstimate,
    Tokenizer,
    estimateSingleUser(model, text) {
      const index = modelIndex.get(string(model))
      if (index === undefined) throw invalid(`unknown single-user-message model ${debug(model)}`)
      const len = writeText(text)
      return checked(wasm.estimate_single_user(index, textPtr, len))
    },
    requestModels: () => [...models],
    tokenizers: () => [...names],
  }
}
