// The litetok API over an instance of the WebAssembly module built from `bindings/wasm`.

const PAGE = 1 << 16
const ENCODE_INTO_MAX = 4 << 20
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

  const bytes = (ptr, len) => new Uint8Array(wasm.memory.buffer, ptr, len)
  const checked = (n) => {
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

  function reserve(len) {
    const need = head + len
    if (need <= size) return
    const end = wasm.memory.buffer.byteLength
    if (slot + size !== end) {
      slot = end
      size = 0
    }
    const pages = Math.ceil((need - size) / PAGE)
    wasm.memory.grow(pages)
    size += pages * PAGE
  }

  // Calls `call(ptr, len)` with the text as UTF-8 in the module's memory. A JavaScript string
  // needs at most three bytes per UTF-16 unit, so most strings encode straight into place. A
  // longer one is encoded first, to reserve only the bytes it has.
  function withText(text, call) {
    let utf8 = text
    if (!(text instanceof Uint8Array)) {
      const most = string(text).length * 3
      if (most <= ENCODE_INTO_MAX) {
        reserve(most)
        return call(slot + head, encoder.encodeInto(text, bytes(slot + head, most)).written)
      }
      utf8 = encoder.encode(text)
    }
    reserve(utf8.length)
    bytes(slot + head, utf8.length).set(utf8)
    return call(slot + head, utf8.length)
  }

  // The lines `write(ptr, cap)` leaves in the text buffer. It returns their length, which is
  // more than `cap` when they did not fit.
  function lines(write) {
    reserve(1024)
    let len = write(slot + head, size - head)
    if (len > size - head) {
      reserve(len)
      len = write(slot + head, size - head)
    }
    return decoder
      .decode(bytes(slot + head, len))
      .split('\n')
      .filter(Boolean)
  }

  const rows = lines(wasm.tokenizers).map((line) => line.split(' '))
  const names = rows.map(([name]) => name)
  const models = lines(wasm.request_models)

  // A checkpoint lives in JavaScript as its bytes, so it is garbage collected like any object.
  class PrefixEstimate {
    #state

    constructor(given, state) {
      if (given !== key) throw new TypeError('use Tokenizer.prefix()')
      this.#state = state
    }

    append(suffix) {
      withText(suffix, (ptr, len) => {
        bytes(slot, stateSize).set(this.#state)
        checked(wasm.prefix_append(slot, ptr, len))
        this.#state.set(bytes(slot, stateSize))
      })
    }

    estimate() {
      bytes(slot, stateSize).set(this.#state)
      return wasm.prefix_estimate(slot)
    }

    fork() {
      return new PrefixEstimate(key, this.#state.slice())
    }
  }

  class Tokenizer {
    #index

    constructor(name) {
      this.#index = names.indexOf(string(name))
      if (this.#index < 0) {
        throw invalid(`unknown tokenizer ${debug(name)}; supported: ${names.join(', ')}`)
      }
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
      return checked(withText(text, (ptr, len) => wasm.count_estimate(this.#index, ptr, len)))
    }

    prefix() {
      reserve(0)
      wasm.prefix_new(this.#index, slot)
      return new PrefixEstimate(key, bytes(slot, stateSize).slice())
    }
  }

  return {
    PrefixEstimate,
    Tokenizer,
    estimateSingleUser(model, text) {
      const index = models.indexOf(string(model))
      if (index < 0) throw invalid(`unknown single-user-message model ${debug(model)}`)
      return checked(withText(text, (ptr, len) => wasm.estimate_single_user(index, ptr, len)))
    },
    requestModels: () => [...models],
    tokenizers: () => [...names],
  }
}
